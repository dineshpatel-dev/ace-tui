use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

fn is_blank_row(buf: &Buffer, y: u16) -> bool {
    let area = buf.area;
    (area.left()..area.right()).all(|x| {
        buf.cell((x, y)).is_some_and(|c| {
            c.symbol() == " "
                && c.fg == Color::Reset
                && c.bg == Color::Reset
                && c.modifier.is_empty()
        })
    })
}

/// Renders the cells of a ratatui [`Buffer`] into an ANSI-escaped string
/// suitable for printing to a regular terminal.  Each buffer row becomes one
/// line; consecutive cells that share the same style are emitted as a single
/// styled run to keep the output compact.  Trailing blank rows and trailing
/// blank cells within each row are stripped so only the actual REPL content
/// is appended to the terminal scrollback.
pub fn buffer_to_ansi(buf: &Buffer) -> String {
    let area = buf.area;

    // Find the last row that has any non-blank content so we don't print a
    // full screen-height of empty lines after the REPL session.
    let last_content_row = (area.top()..area.bottom())
        .rev()
        .find(|&y| !is_blank_row(buf, y))
        .map(|y| y + 1) // exclusive
        .unwrap_or(area.top());

    if last_content_row == area.top() {
        return String::new();
    }

    // Pre-allocate: rough upper bound of cols * rows * ~10 bytes per cell.
    let mut out = String::with_capacity(area.width as usize * area.height as usize * 6);

    for y in area.top()..last_content_row {
        if y > area.top() {
            out.push('\n');
        }

        // Find the last non-blank column so we can skip trailing spaces.
        let last_col = (area.left()..area.right())
            .rev()
            .find(|&x| {
                buf.cell((x, y)).is_some_and(|c| {
                    c.symbol() != " "
                        || c.fg != Color::Reset
                        || c.bg != Color::Reset
                        || !c.modifier.is_empty()
                })
            })
            .map(|x| x + 1) // exclusive
            .unwrap_or(area.left());

        // Emit styled runs.
        let mut cur_fg = Color::Reset;
        let mut cur_bg = Color::Reset;
        let mut cur_mod = Modifier::empty();
        let mut style_open = false;

        for x in area.left()..last_col {
            let Some(cell) = buf.cell((x, y)) else {
                continue;
            };
            if cell.skip {
                continue;
            }

            if cell.fg != cur_fg || cell.bg != cur_bg || cell.modifier != cur_mod {
                if style_open {
                    out.push_str("\x1b[0m");
                }
                cur_fg = cell.fg;
                cur_bg = cell.bg;
                cur_mod = cell.modifier;
                push_ansi_style(&mut out, cur_fg, cur_bg, cur_mod);
                style_open = true;
            }

            out.push_str(cell.symbol());
        }

        if style_open {
            out.push_str("\x1b[0m");
        }
    }

    // Ensure the snapshot ends with a newline so the shell prompt appears on a
    // fresh line after the content.
    out.push('\n');
    out
}

/// Appends SGR escape codes for the given fg colour, bg colour, and modifier
/// flags.  Skips the colour code entirely when the colour is `Reset` so the
/// terminal's default colour shows through.
fn push_ansi_style(out: &mut String, fg: Color, bg: Color, modifier: Modifier) {
    if !modifier.is_empty() {
        if modifier.contains(Modifier::BOLD) {
            out.push_str("\x1b[1m");
        }
        if modifier.contains(Modifier::DIM) {
            out.push_str("\x1b[2m");
        }
        if modifier.contains(Modifier::ITALIC) {
            out.push_str("\x1b[3m");
        }
        if modifier.contains(Modifier::UNDERLINED) {
            out.push_str("\x1b[4m");
        }
        if modifier.contains(Modifier::SLOW_BLINK) {
            out.push_str("\x1b[5m");
        }
        if modifier.contains(Modifier::RAPID_BLINK) {
            out.push_str("\x1b[6m");
        }
        if modifier.contains(Modifier::REVERSED) {
            out.push_str("\x1b[7m");
        }
        if modifier.contains(Modifier::HIDDEN) {
            out.push_str("\x1b[8m");
        }
        if modifier.contains(Modifier::CROSSED_OUT) {
            out.push_str("\x1b[9m");
        }
    }
    push_color(out, fg, false);
    push_color(out, bg, true);
}

fn push_color(out: &mut String, color: Color, is_bg: bool) {
    let base_fg: u8 = if is_bg { 40 } else { 30 };
    match color {
        Color::Reset => {} // let terminal default show through
        Color::Black => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg).to_string());
            out.push('m');
        }
        Color::Red => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 1).to_string());
            out.push('m');
        }
        Color::Green => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 2).to_string());
            out.push('m');
        }
        Color::Yellow => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 3).to_string());
            out.push('m');
        }
        Color::Blue => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 4).to_string());
            out.push('m');
        }
        Color::Magenta => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 5).to_string());
            out.push('m');
        }
        Color::Cyan => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 6).to_string());
            out.push('m');
        }
        Color::Gray => {
            out.push_str("\x1b[");
            out.push_str(&(base_fg + 7).to_string());
            out.push('m');
        }
        Color::DarkGray => {
            let c: u8 = if is_bg { 100 } else { 90 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::LightRed => {
            let c: u8 = if is_bg { 101 } else { 91 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::LightGreen => {
            let c: u8 = if is_bg { 102 } else { 92 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::LightYellow => {
            let c: u8 = if is_bg { 103 } else { 93 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::LightBlue => {
            let c: u8 = if is_bg { 104 } else { 94 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::LightMagenta => {
            let c: u8 = if is_bg { 105 } else { 95 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::LightCyan => {
            let c: u8 = if is_bg { 106 } else { 96 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::White => {
            let c: u8 = if is_bg { 107 } else { 97 };
            out.push_str("\x1b[");
            out.push_str(&c.to_string());
            out.push('m');
        }
        Color::Rgb(r, g, b) => {
            let kind: u8 = if is_bg { 48 } else { 38 };
            out.push_str(&format!("\x1b[{kind};2;{r};{g};{b}m"));
        }
        Color::Indexed(i) => {
            let kind: u8 = if is_bg { 48 } else { 38 };
            out.push_str(&format!("\x1b[{kind};5;{i}m"));
        }
    }
}
