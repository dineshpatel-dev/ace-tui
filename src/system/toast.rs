use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::themes::{
    THEME_TOAST_CLOSE_GLYPH, THEME_TOAST_DURATION_MS, THEME_TOAST_ERROR, THEME_TOAST_INFO,
    THEME_TOAST_SUCCESS, THEME_TOAST_WARNING, THEME_TOAST_WIDTH, Theme,
};
use crate::traits::ToastKind;

const TOAST_GAP: u16 = 1;
/// Minimum toast height (timer row + 1 text row + 1 blank padding row).
const TOAST_MIN_HEIGHT: u16 = 3;
/// Maximum text rows before truncation.
const TOAST_MAX_TEXT_ROWS: usize = 4;

/// Process-wide sink for error toasts. Set once via
/// [`set_error_toast_sink`]; every `ToastKind::Error` toast is forwarded
/// through this hook *in addition to* being shown on screen, so an error
/// log on disk has full details for every error a user sees.
type ErrorToastSink = Box<dyn Fn(&str) + Send + Sync + 'static>;
static ERROR_TOAST_SINK: OnceLock<ErrorToastSink> = OnceLock::new();

/// Install a global hook that receives the message of every
/// `ToastKind::Error` toast. Intended for routing toasts into a file
/// logger. First call wins; later calls are ignored.
pub fn set_error_toast_sink<F>(sink: F)
where
    F: Fn(&str) + Send + Sync + 'static,
{
    let _ = ERROR_TOAST_SINK.set(Box::new(sink));
}

/// Which corner of the screen toasts stack from.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ToastCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

struct Toast {
    id: u64,
    kind: ToastKind,
    message: String,
    created_at: Instant,
    expires_at: Option<Instant>,
}

/// Rendered geometry of a single toast: (toast_id, toast_rect, close_button_rect).
type RenderedToast = (u64, Rect, Rect);

pub struct ToastManager {
    toasts: Vec<Toast>,
    next_id: u64,
    corner: ToastCorner,
    rendered: RefCell<Vec<RenderedToast>>,
}

impl Default for ToastManager {
    fn default() -> Self {
        Self {
            toasts: Vec::new(),
            next_id: 0,
            corner: ToastCorner::default(),
            rendered: RefCell::new(Vec::new()),
        }
    }
}

impl ToastManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_corner(mut self, corner: ToastCorner) -> Self {
        self.corner = corner;
        self
    }

    pub fn set_corner(&mut self, corner: ToastCorner) {
        self.corner = corner;
    }

    /// Push a new toast and return its id.
    ///
    /// `duration_ms`:
    /// - `None`     — use the theme default (`THEME_TOAST_DURATION_MS`, default 5 s)
    /// - `Some(0)`  — never auto-dismiss
    /// - `Some(n)`  — dismiss after n ms
    pub fn push(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        duration_ms: Option<u64>,
        theme: &Theme,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let now = Instant::now();
        let effective_ms = duration_ms
            .unwrap_or_else(|| theme.u16_or_default(THEME_TOAST_DURATION_MS, 5000) as u64);
        let expires_at = if effective_ms > 0 {
            Some(now + Duration::from_millis(effective_ms))
        } else {
            None
        };
        let message = message.into();
        if matches!(kind, ToastKind::Error) {
            if let Some(sink) = ERROR_TOAST_SINK.get() {
                sink(&message);
            }
        }
        self.toasts.push(Toast {
            id,
            kind,
            message,
            created_at: now,
            expires_at,
        });
        id
    }

    pub fn dismiss(&mut self, id: u64) {
        self.toasts.retain(|t| t.id != id);
    }

    /// Remove any toasts whose auto-dismiss time has passed.
    pub fn tick(&mut self, now: Instant) {
        self.toasts
            .retain(|t| t.expires_at.map(|e| e > now).unwrap_or(true));
    }

    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    /// Iterate over the screen rects of all currently-rendered toasts.
    /// Used for overlay suppression in AppRoot.
    pub fn overlay_rects(&self) -> impl Iterator<Item = Rect> + '_ {
        let guard = self.rendered.borrow();
        guard
            .iter()
            .map(|(_, r, _)| *r)
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// If `(column, row)` lands on a close button, dismiss that toast and return `true`.
    pub fn handle_click(&mut self, column: u16, row: u16) -> bool {
        let hit = self
            .rendered
            .borrow()
            .iter()
            .find(|(_, _, close)| {
                column >= close.x
                    && column < close.x + close.width
                    && row >= close.y
                    && row < close.y + close.height
            })
            .map(|(id, _, _)| *id);
        if let Some(id) = hit {
            self.dismiss(id);
            true
        } else {
            false
        }
    }

    /// Render all active toasts onto `buf` and refresh `self.rendered` for hit-testing.
    pub fn render(&self, screen: Rect, buf: &mut Buffer, theme: &Theme) {
        let now = Instant::now();
        let toast_width = theme
            .u16_or_default(THEME_TOAST_WIDTH, 42)
            .min(screen.width);
        let close_glyph = theme.text_or_default(THEME_TOAST_CLOSE_GLYPH, "x");

        // Text columns: 1-char left pad, 1-char right pad.
        let text_area_width = toast_width.saturating_sub(2) as usize;

        // 'x' is inset 1 from the right edge.
        let close_col_offset = toast_width.saturating_sub(2); // relative to toast x
        // Progress bar: from col 0 to (close_col_offset - 3), leaving 2-char gap before 'x'.
        // bar_width = close_col_offset - 2  (cols 0 .. bar_width-1)
        let bar_width = close_col_offset.saturating_sub(2);

        // x position of the toast (left edge).
        let toast_x = match self.corner {
            ToastCorner::TopLeft | ToastCorner::BottomLeft => screen.x,
            ToastCorner::TopRight | ToastCorner::BottomRight => {
                screen.x + screen.width.saturating_sub(toast_width)
            }
        };

        // Pre-compute wrapped lines and heights so we can stack correctly.
        struct Layout {
            y: u16,
            height: u16,
            lines: Vec<String>,
        }

        let mut layouts: Vec<(usize, Layout)> = Vec::new();
        let mut stack_offset: u16 = 0; // cumulative rows consumed so far (heights + gaps)

        for (idx, toast) in self.toasts.iter().enumerate() {
            let lines = wrap_text(&toast.message, text_area_width);
            let text_rows = lines.len().min(TOAST_MAX_TEXT_ROWS) as u16;
            // height = timer row (1) + text rows + blank bottom row (1), min 3
            let height = (1 + text_rows + 1).max(TOAST_MIN_HEIGHT);

            let y = match self.corner {
                ToastCorner::TopLeft | ToastCorner::TopRight => screen.y + stack_offset,
                ToastCorner::BottomLeft | ToastCorner::BottomRight => {
                    screen.y + screen.height.saturating_sub(stack_offset + height)
                }
            };

            if y < screen.y || y + height > screen.y + screen.height {
                break; // No more space.
            }

            stack_offset += height + TOAST_GAP;
            layouts.push((idx, Layout { y, height, lines }));
        }

        let mut new_rendered: Vec<RenderedToast> = Vec::new();

        for (idx, layout) in layouts {
            let toast = &self.toasts[idx];
            let Layout { y, height, lines } = layout;

            let toast_rect = Rect::new(toast_x, y, toast_width, height);

            let theme_key = match toast.kind {
                ToastKind::Info => THEME_TOAST_INFO,
                ToastKind::Success => THEME_TOAST_SUCCESS,
                ToastKind::Warning => THEME_TOAST_WARNING,
                ToastKind::Error => THEME_TOAST_ERROR,
            };
            let colors = theme.fgbg_or_default(theme_key);
            let style = Style::default().fg(colors.fg).bg(colors.bg);

            // Clear the toast area — set_style alone leaves existing symbols visible.
            fill_rect(buf, toast_rect, style);

            // --- Top row: countdown progress bar + 'x' ---
            let close_x = toast_x + close_col_offset;
            let close_rect = Rect::new(close_x, y, 1, 1);

            // Render progress bar (only when there is a finite expiry).
            if let Some(expires_at) = toast.expires_at {
                let total = expires_at
                    .duration_since(toast.created_at)
                    .as_secs_f64()
                    .max(0.001);
                let elapsed = now.duration_since(toast.created_at).as_secs_f64();
                let remaining = ((total - elapsed) / total).clamp(0.0, 1.0);
                let filled = (remaining * bar_width as f64).round() as u16;

                for col in 0..bar_width {
                    if let Some(cell) = buf.cell_mut((toast_x + col, y)) {
                        if col < filled {
                            cell.set_symbol("\u{2588}"); // █ full block
                        } else {
                            cell.set_symbol(" ");
                        }
                        cell.set_style(style);
                    }
                }
            }

            // Render 'x' close button.
            if let Some(cell) = buf.cell_mut((close_x, y)) {
                cell.set_symbol(&close_glyph);
                cell.set_style(style);
            }

            // --- Text rows (starting at y + 1) ---
            for (row_idx, line) in lines.iter().take(TOAST_MAX_TEXT_ROWS).enumerate() {
                let text_y = y + 1 + row_idx as u16;
                if text_y >= y + height {
                    break;
                }
                let text_rect = Rect::new(toast_x, text_y, toast_width, 1);
                Paragraph::new(Line::from(Span::styled(format!(" {line}"), style)))
                    .render(text_rect, buf);
            }

            new_rendered.push((toast.id, toast_rect, close_rect));
        }

        *self.rendered.borrow_mut() = new_rendered;
    }
}

/// Fill every cell in `rect` with a space and the given style, fully overwriting any
/// existing symbols so the background colour is solid.
fn fill_rect(buf: &mut Buffer, rect: Rect, style: Style) {
    let blank = " ".repeat(rect.width as usize);
    for row in rect.y..rect.y.saturating_add(rect.height) {
        buf.set_string(rect.x, row, &blank, style);
    }
}

/// Wrap `text` to lines of at most `width` characters (greedy word-wrap).
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![String::new()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;

    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if current_len == 0 {
            // First word on this line — truncate if longer than width.
            if word_len <= width {
                current.push_str(word);
                current_len = word_len;
            } else {
                // Word wider than column: hard-break it.
                let chunk: String = word.chars().take(width).collect();
                lines.push(chunk);
                current.clear();
                current_len = 0;
            }
        } else if current_len + 1 + word_len <= width {
            current.push(' ');
            current.push_str(word);
            current_len += 1 + word_len;
        } else {
            lines.push(std::mem::take(&mut current));
            current_len = 0;
            if word_len <= width {
                current.push_str(word);
                current_len = word_len;
            } else {
                let chunk: String = word.chars().take(width).collect();
                lines.push(chunk);
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}
