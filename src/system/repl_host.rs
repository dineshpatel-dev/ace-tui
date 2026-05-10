use std::io;
use std::time::Duration;

use crate::components::repl_pane::ReplPane;
use crate::system::{AppRoot, Id, SnapshotHost};
use crate::themes::Theme;
use crate::traits::{Focusable, Themed, UiAction, WidgetNode};

/// Output returned by the REPL command handler.
pub enum ReplOutput {
    /// One or more plain text lines to append.
    Lines(Vec<String>),
    /// A widget (e.g. a `TableView`) to display with a fixed logical row height.
    Widget {
        widget: Box<dyn WidgetNode<Id>>,
        height: u16,
    },
}

/// Hosts an interactive REPL in the alternate screen.
///
/// On exit (Esc / Ctrl+C) the session is printed to the terminal's scrollback
/// via the `SnapshotHost` mechanism.
pub struct ReplHost {
    command_handler: Box<dyn FnMut(&str) -> ReplOutput>,
    theme: Option<Theme>,
}

impl ReplHost {
    pub fn new<F>(handler: F) -> Self
    where
        F: FnMut(&str) -> ReplOutput + 'static,
    {
        Self {
            command_handler: Box::new(handler),
            theme: None,
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Runs the REPL event loop in the alternate screen.
    ///
    /// When the user quits (Esc / Ctrl+C) the final frame is printed to the
    /// terminal's scrollback history.
    pub fn run_event_loop(self, poll_timeout: Duration) -> io::Result<()> {
        // ID counter; start at 0 and increment for each new widget/input.
        let mut next_id: u64 = 0;
        let mut alloc_id = || {
            let id = Id::tag_id(next_id as usize);
            next_id += 1;
            id
        };

        let pane_id = alloc_id();
        let first_input_id = alloc_id();

        let mut pane = ReplPane::new(pane_id);
        if let Some(theme) = &self.theme {
            pane.apply_theme(theme.clone());
        }
        pane.push_input(first_input_id);

        let mut app = AppRoot::new(Id::tag("repl.app"), pane);
        if let Some(theme) = self.theme {
            app = app.with_theme(theme);
        }
        app.set_focused(true);

        let mut command_handler = self.command_handler;

        let app = app.on_action_if(
            |action| matches!(action, UiAction::InputSubmitted { .. }),
            move |app, action| {
                if let UiAction::InputSubmitted { text, .. } = action {
                    let text = text.clone();
                    let pane = app.child_mut();
                    pane.freeze_last_input();

                    let output = command_handler(&text);
                    match output {
                        ReplOutput::Lines(lines) => {
                            for line in lines {
                                pane.push_text(line);
                            }
                        }
                        ReplOutput::Widget { widget, height } => {
                            let output_id = Id::tag_id(next_id as usize);
                            next_id += 1;
                            pane.push_output(output_id, widget, height);
                        }
                    }

                    let new_input_id = Id::tag_id(next_id as usize);
                    next_id += 1;
                    pane.push_input(new_input_id);
                }
            },
        );

        SnapshotHost::new(app).run_event_loop(poll_timeout)
    }
}
