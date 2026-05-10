use std::hash::Hash;
use std::io::{self, Stdout, Write as _};
use std::time::Duration;

use crossterm::cursor;
use crossterm::event;
use crossterm::execute;
use crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::{Terminal, TerminalOptions, Viewport};

use crate::system::snapshot::buffer_to_ansi;
use crate::system::{AppEventResult, AppRoot};
use crate::traits::{Focusable, Render, Widget};

pub struct AlternateHost<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> {
    app: AppRoot<Id, C>,
}

pub struct SnapshotHost<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> {
    app: AppRoot<Id, C>,
}

pub struct InlineHost<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> {
    app: AppRoot<Id, C>,
    viewport_height: u16,
}

struct HostSession<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> {
    app: AppRoot<Id, C>,
    terminal: Terminal<CrosstermBackend<Stdout>>,
    last_area: Rect,
    mode: HostMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HostMode {
    Alternate,
    Inline,
    /// Like `Alternate`, but on quit the last rendered frame is printed to
    /// stdout so it persists in the terminal's scrollback history.
    Snapshot,
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> AlternateHost<Id, C> {
    pub fn new(app: AppRoot<Id, C>) -> Self {
        Self { app }
    }

    pub fn run_event_loop(mut self, poll_timeout: Duration) -> io::Result<()> {
        self.app.set_focused(true);
        let mut session = HostSession::new_alternate(self.app)?;
        session.draw()?;
        loop {
            match session.poll_and_handle(poll_timeout)? {
                AppEventResult::Quit => break,
                AppEventResult::Continue => session.draw()?,
                AppEventResult::NoRedraw => {}
            }
        }
        Ok(())
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> SnapshotHost<Id, C> {
    pub fn new(app: AppRoot<Id, C>) -> Self {
        Self { app }
    }

    /// Runs the app in the alternate screen.  When the event loop exits the
    /// last rendered frame is printed to stdout so it persists in the
    /// terminal's scrollback history.
    pub fn run_event_loop(mut self, poll_timeout: Duration) -> io::Result<()> {
        self.app.set_focused(true);
        let mut session = HostSession::new_snapshot(self.app)?;
        session.draw()?;
        loop {
            match session.poll_and_handle(poll_timeout)? {
                AppEventResult::Quit => break,
                AppEventResult::Continue => session.draw()?,
                AppEventResult::NoRedraw => {}
            }
        }
        Ok(())
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> InlineHost<Id, C> {
    pub fn new(app: AppRoot<Id, C>, viewport_height: u16) -> Self {
        Self {
            app,
            viewport_height,
        }
    }

    pub fn run_event_loop(mut self, poll_timeout: Duration) -> io::Result<()> {
        self.app.set_focused(true);
        let mut session = HostSession::new_inline(self.app, self.viewport_height)?;
        session.draw()?;
        loop {
            match session.poll_and_handle(poll_timeout)? {
                AppEventResult::Quit => break,
                AppEventResult::Continue => session.draw()?,
                AppEventResult::NoRedraw => {}
            }
        }
        Ok(())
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> HostSession<Id, C> {
    fn new_alternate(app: AppRoot<Id, C>) -> io::Result<Self> {
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, event::EnableMouseCapture)?;
        enable_raw_mode()?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self {
            app,
            terminal,
            last_area: Rect::default(),
            mode: HostMode::Alternate,
        })
    }

    fn new_snapshot(app: AppRoot<Id, C>) -> io::Result<Self> {
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, event::EnableMouseCapture)?;
        enable_raw_mode()?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self {
            app,
            terminal,
            last_area: Rect::default(),
            mode: HostMode::Snapshot,
        })
    }

    fn new_inline(app: AppRoot<Id, C>, viewport_height: u16) -> io::Result<Self> {
        let mut stdout = io::stdout();
        execute!(stdout, event::EnableMouseCapture)?;
        enable_raw_mode()?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::with_options(
            backend,
            TerminalOptions {
                viewport: Viewport::Inline(viewport_height),
            },
        )?;
        Ok(Self {
            app,
            terminal,
            last_area: Rect::default(),
            mode: HostMode::Inline,
        })
    }

    fn draw(&mut self) -> io::Result<()> {
        let mut drawn_area = self.last_area;
        self.terminal
            .draw(|f| {
                drawn_area = f.area();
                self.app.render(f, drawn_area);
            })
            .map(|_| {
                self.last_area = drawn_area;
            })?;

        if matches!(self.mode, HostMode::Inline) {
            // Place the cursor on the last row of the viewport, not beyond it.
            //
            // ratatui's compute_inline_size() (called on every resize) reads two values:
            //   offset = last_known_cursor_pos.y - viewport_area.top()
            //   pos.y  = backend.get_cursor_position()  ← actual terminal cursor
            // and computes: new_viewport_y = pos.y - offset
            //
            // For the viewport to stay stable, pos.y must equal last_known_cursor_pos.y.
            // If we set the cursor to `y + height` (one past the viewport), on terminals where
            // the viewport fills the screen that row is out-of-bounds and the terminal clamps
            // the actual cursor to `y + height - 1`.  last_known_cursor_pos stores the
            // unclamped value, so pos.y ≠ last_known_cursor_pos.y → viewport drifts -1 per resize.
            //
            // Placing the cursor on `y + height - 1` (last row, always in-bounds) keeps both
            // values equal and makes lines_after_cursor = height-(height-1)-1 = 0, so
            // compute_inline_size never scrolls the terminal on resize.
            let last_row = self
                .last_area
                .y
                .saturating_add(self.last_area.height)
                .saturating_sub(1);
            self.terminal.set_cursor_position((0, last_row))?;
            self.terminal.hide_cursor()?;
        }

        Ok(())
    }

    fn poll_and_handle(&mut self, timeout: Duration) -> io::Result<AppEventResult> {
        if !event::poll(timeout)? {
            self.app.handle_idle(self.last_area);
            return Ok(AppEventResult::Continue);
        }

        let event = event::read()?;
        if matches!(event, event::Event::Resize(_, _)) {
            if matches!(self.mode, HostMode::Inline) {
                self.clear_inline_viewport();
            }
            self.terminal.autoresize()?;
            self.last_area = self.terminal.get_frame().area();
            self.draw()?;
            return Ok(AppEventResult::Continue);
        }
        Ok(self.app.handle_terminal_event(self.last_area, event))
    }

    fn clear_inline_viewport(&mut self) {
        let last_row = self
            .last_area
            .y
            .saturating_add(self.last_area.height)
            .saturating_sub(1);

        // When the terminal shrinks, last_row may now be beyond the new terminal height.
        // Issuing MoveTo on an out-of-bounds row on Windows ConHost causes a terminal
        // scroll, which corrupts the display.  Clamp every cursor movement to the
        // last valid row of the *current* terminal.
        let term_height = self.terminal.size().map(|s| s.height).unwrap_or(u16::MAX);
        let safe_last = last_row.min(term_height.saturating_sub(1));

        let backend = self.terminal.backend_mut();
        for row in self.last_area.y..=safe_last {
            let _ = execute!(
                backend,
                cursor::MoveTo(0, row),
                Clear(ClearType::CurrentLine)
            );
        }
        // Restore cursor to safe_last.
        // last_known_cursor_pos is still `last_row` (set by the previous draw()), so
        // compute_inline_size will compute offset = height-1 from last_known_cursor_pos
        // and read pos.y = safe_last from the backend.  When the terminal shrank,
        // safe_last == term_height-1, giving new_y = term_height-height (correct bottom).
        // When the terminal didn't shrink, safe_last == last_row and both values agree.
        let _ = execute!(backend, cursor::MoveTo(0, safe_last));
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> Drop
    for HostSession<Id, C>
{
    fn drop(&mut self) {
        // Capture the snapshot before touching the terminal so the buffer is
        // still valid (alternate screen still active, raw mode still on).
        let snapshot = if matches!(self.mode, HostMode::Snapshot) {
            Some(buffer_to_ansi(self.terminal.current_buffer_mut()))
        } else {
            None
        };

        disable_raw_mode().ok();
        match self.mode {
            HostMode::Alternate | HostMode::Snapshot => {
                execute!(
                    self.terminal.backend_mut(),
                    LeaveAlternateScreen,
                    event::DisableMouseCapture
                )
                .ok();
            }
            HostMode::Inline => {
                let below_viewport = self.last_area.y.saturating_add(self.last_area.height);
                execute!(
                    self.terminal.backend_mut(),
                    event::DisableMouseCapture,
                    cursor::MoveTo(0, below_viewport)
                )
                .ok();
            }
        }
        self.terminal.show_cursor().ok();

        if let Some(snapshot) = snapshot {
            // Write through the same backend handle that issued LeaveAlternateScreen
            // so there are no ordering or encoding issues on Windows.
            let backend = self.terminal.backend_mut();
            let _ = backend.write_all(snapshot.as_bytes());
            let _ = backend.flush();
        }
    }
}
