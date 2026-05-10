use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::Line;
use unicode_width::UnicodeWidthChar;

/// Characters that render as 2 columns in modern terminals (e.g. Windows Terminal)
/// but are classified as Neutral width by Unicode and therefore not covered by
/// `width_cjk`. Add any character here that your terminal fonts display as fullwidth.
const TERMINAL_WIDE_CHARS: &[char] = &[
    '\u{2714}', // HEAVY CHECK MARK
    '\u{2716}', // HEAVY MULTIPLICATION X
    '\u{26C9}', // filter inactive icon
    '\u{26CA}', // filter active icon
];

const TERMINAL_NARROW_CHARS: &[char] = &[
    '\u{25BC}', // down chevron used by SelectBox
    '\u{25B2}', // up chevron used by SelectBox
];

pub fn screen_width(text: &str) -> usize {
    text.chars().map(|c| char_screen_width(c) as usize).sum()
}

pub fn char_screen_width(ch: char) -> u16 {
    if TERMINAL_WIDE_CHARS.contains(&ch) {
        return 2;
    }
    if TERMINAL_NARROW_CHARS.contains(&ch) {
        return 1;
    }
    UnicodeWidthChar::width_cjk(ch)
        .unwrap_or(0)
        .min(u16::MAX as usize) as u16
}

pub fn clip_to_width(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let ch_w = char_screen_width(ch) as usize;
        if used.saturating_add(ch_w) > width {
            break;
        }
        out.push(ch);
        used = used.saturating_add(ch_w);
    }
    out
}

pub fn write_styled_line(buf: &mut Buffer, area: Rect, line: &Line<'_>) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let y = area.y;
    let mut x = area.x;
    let end_x = area.x.saturating_add(area.width);
    for span in &line.spans {
        for ch in span.content.chars() {
            let width = char_screen_width(ch).max(1);
            if x >= end_x {
                return;
            }
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_symbol(&ch.to_string());
                cell.set_style(span.style);
            }
            if width > 1 {
                for extra in 1..width {
                    let next_x = x.saturating_add(extra);
                    if next_x >= end_x {
                        return;
                    }
                    if let Some(cell) = buf.cell_mut((next_x, y)) {
                        cell.set_symbol(" ");
                        cell.set_style(span.style);
                    }
                }
            }
            x = x.saturating_add(width);
        }
    }
}
