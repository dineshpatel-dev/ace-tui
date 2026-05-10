use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::widgets::Clear;

use crate::components::padding::{Padding, inset_rect};

#[derive(Clone, Copy, Debug)]
pub struct ModalOverlayState {
    pub percent_x: u16,
    pub percent_y: u16,
    pub clear_background: bool,
    pub padding: Padding,
}

impl Default for ModalOverlayState {
    fn default() -> Self {
        Self {
            percent_x: 90,
            percent_y: 70,
            clear_background: true,
            padding: Padding::default(),
        }
    }
}

pub fn draw_modal_overlay<F>(
    frame: &mut Frame,
    area: Rect,
    state: ModalOverlayState,
    draw_content: F,
) where
    F: FnOnce(&mut Frame, Rect),
{
    let modal_area = centered_rect(state.percent_x, state.percent_y, area);
    let modal_outer = inset_rect(modal_area, state.padding.margin);
    if state.clear_background {
        frame.render_widget(Clear, modal_outer);
    }
    let content = inset_rect(modal_outer, state.padding.padding);
    draw_content(frame, content);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
