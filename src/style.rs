//! Text styling utilities - equivalent to rcurses String extensions
//!
//! Provides ANSI color and attribute formatting for strings.

/// Apply foreground color (0-255). Resets only fg (SGR 39), not all attributes.
pub fn fg(text: &str, color: u8) -> String {
    format!("\x1b[38;5;{}m{}\x1b[39m", color, text)
}

/// Wrap `text` so it renders in the terminal's native foreground —
/// useful for emoji glyphs that would otherwise be tinted by an
/// outer `fg(...)`. Emits `CSI 39` (default fg) before and after, so
/// the glyph reaches the terminal without any palette override and
/// glass's emoji-routing renders its colour-font form.
pub fn native(text: &str) -> String {
    format!("\x1b[39m{}\x1b[39m", text)
}

/// Apply foreground color from RGB hex string
pub fn fg_rgb(text: &str, hex: &str) -> String {
    if let Some((r, g, b)) = parse_hex(hex) {
        format!("\x1b[38;2;{};{};{}m{}\x1b[39m", r, g, b, text)
    } else {
        text.to_string()
    }
}

/// Apply background color (0-255). Resets only bg (SGR 49), not all attributes.
pub fn bg(text: &str, color: u8) -> String {
    format!("\x1b[48;5;{}m{}\x1b[49m", color, text)
}

/// Apply background color from RGB hex string
pub fn bg_rgb(text: &str, hex: &str) -> String {
    if let Some((r, g, b)) = parse_hex(hex) {
        format!("\x1b[48;2;{};{};{}m{}\x1b[49m", r, g, b, text)
    } else {
        text.to_string()
    }
}

/// Apply both foreground and background (0-255). Resets both fg+bg.
pub fn fb(text: &str, fgc: u8, bgc: u8) -> String {
    format!("\x1b[38;5;{};48;5;{}m{}\x1b[39;49m", fgc, bgc, text)
}

/// Bold. Resets only bold (SGR 22).
pub fn bold(text: &str) -> String {
    format!("\x1b[1m{}\x1b[22m", text)
}

/// Dim / faint. Resets only bold+faint (SGR 22), so surrounding color
/// survives. This is the single most common attribute in the suite's
/// label/value panels, and every app used to hand-roll it.
pub fn dim(text: &str) -> String {
    format!("\x1b[2m{}\x1b[22m", text)
}

/// Italic. Resets only italic (SGR 23).
pub fn italic(text: &str) -> String {
    format!("\x1b[3m{}\x1b[23m", text)
}

/// Underline. Resets only underline (SGR 24).
pub fn underline(text: &str) -> String {
    format!("\x1b[4m{}\x1b[24m", text)
}

/// Blink. Resets only blink (SGR 25).
pub fn blink(text: &str) -> String {
    format!("\x1b[5m{}\x1b[25m", text)
}

/// Reverse video. Resets only reverse (SGR 27).
pub fn reverse(text: &str) -> String {
    format!("\x1b[7m{}\x1b[27m", text)
}

/// Apply multiple style attributes in a single ANSI sequence (no nesting issues).
/// Pass None for fg/bg to leave them at terminal default.
/// attrs: combination of 'b' (bold), 'i' (italic), 'u' (underline), 'l' (blink), 'r' (reverse)
pub fn styled(text: &str, fgc: Option<u8>, bgc: Option<u8>, attrs: &str) -> String {
    let mut codes = Vec::new();
    if let Some(f) = fgc { codes.push(format!("38;5;{}", f)); }
    if let Some(b) = bgc { codes.push(format!("48;5;{}", b)); }
    for ch in attrs.chars() {
        match ch {
            'b' => codes.push("1".to_string()),
            'i' => codes.push("3".to_string()),
            'u' => codes.push("4".to_string()),
            'l' => codes.push("5".to_string()),
            'r' => codes.push("7".to_string()),
            _ => {}
        }
    }
    if codes.is_empty() {
        text.to_string()
    } else {
        format!("\x1b[{}m{}\x1b[0m", codes.join(";"), text)
    }
}

/// Coded format: "fg,bg,biulr" like rcurses .c() method
pub fn coded(text: &str, spec: &str) -> String {
    let parts: Vec<&str> = spec.split(',').collect();
    let mut codes = Vec::new();
    if let Some(fgc) = parts.first() {
        if let Ok(n) = fgc.parse::<u8>() {
            codes.push(format!("38;5;{}", n));
        }
    }
    if let Some(bgc) = parts.get(1) {
        if let Ok(n) = bgc.parse::<u8>() {
            codes.push(format!("48;5;{}", n));
        }
    }
    if let Some(attrs) = parts.get(2) {
        for ch in attrs.chars() {
            match ch {
                'b' => codes.push("1".to_string()),
                'i' => codes.push("3".to_string()),
                'u' => codes.push("4".to_string()),
                'l' => codes.push("5".to_string()),
                'r' => codes.push("7".to_string()),
                _ => {}
            }
        }
    }
    if codes.is_empty() {
        text.to_string()
    } else {
        format!("\x1b[{}m{}\x1b[0m", codes.join(";"), text)
    }
}

/// Truecolor (24-bit) sibling of `coded`: optional (r,g,b) fg/bg. Terminates
/// with a full reset (`\x1b[0m`) so a host pane restores its own colors after.
pub fn coded_rgb(text: &str, fg: Option<(u8, u8, u8)>, bg: Option<(u8, u8, u8)>) -> String {
    let mut codes = Vec::new();
    if let Some((r, g, b)) = fg { codes.push(format!("38;2;{};{};{}", r, g, b)); }
    if let Some((r, g, b)) = bg { codes.push(format!("48;2;{};{};{}", r, g, b)); }
    if codes.is_empty() {
        text.to_string()
    } else {
        format!("\x1b[{}m{}\x1b[0m", codes.join(";"), text)
    }
}

/// Truecolor with attributes, in ONE escape sequence.
///
/// The 24-bit counterpart of `styled`: optional (r,g,b) foreground and
/// background plus any of `b` bold, `d` dim, `i` italic, `u` underline,
/// `l` blink, `r` reverse. Terminates with a full reset so a host pane
/// restores its own colors afterwards.
///
/// Use this instead of writing `\x1b[1;38;2;…m` by hand: nesting
/// `bold(coded_rgb(…))` works but emits two sequences per span, and the
/// inner reset silently cancels the outer attribute on some terminals.
pub fn rgb(text: &str, fg: Option<(u8, u8, u8)>, bg: Option<(u8, u8, u8)>, attrs: &str) -> String {
    let mut codes = Vec::new();
    for ch in attrs.chars() {
        match ch {
            'b' => codes.push("1".to_string()),
            'd' => codes.push("2".to_string()),
            'i' => codes.push("3".to_string()),
            'u' => codes.push("4".to_string()),
            'l' => codes.push("5".to_string()),
            'r' => codes.push("7".to_string()),
            _ => {}
        }
    }
    if let Some((r, g, b)) = fg {
        codes.push(format!("38;2;{r};{g};{b}"));
    }
    if let Some((r, g, b)) = bg {
        codes.push(format!("48;2;{r};{g};{b}"));
    }
    if codes.is_empty() {
        text.to_string()
    } else {
        format!("\x1b[{}m{}\x1b[0m", codes.join(";"), text)
    }
}

/// A bare SGR reset, for callers assembling their own spans.
pub const RESET: &str = "\x1b[0m";

/// Bare attribute setters, for spans the caller closes itself.
pub const DIM: &str = "\x1b[2m";
pub const BOLD: &str = "\x1b[1m";
pub const REVERSE: &str = "\x1b[7m";
/// Ends REVERSE and nothing else (SGR 27): colours and bold stay as they are.
pub const REVERSE_OFF: &str = "\x1b[27m";

/// An OSC 8 hyperlink: `label` becomes clickable, pointing at `url`.
///
/// Wrap the label yourself for styling — `hyperlink(url, &underline(text))`
/// — so this stays one concern. The link is closed with an empty OSC 8,
/// which is what stops terminals underlining the rest of the line.
///
/// Note for multi-stage renderers: only ONE stage may emit OSC 8. A later
/// URL-matching pass will otherwise find the URL *inside* this escape and
/// nest a second link, which kitty and glass resolve by eating the rest
/// of the line.
/// The two halves of an OSC 8 link, for streaming writers that emit the
/// opener, then arbitrary styled runs, then the closer. Prefer
/// `hyperlink` when the label is a single string.
pub fn hyperlink_open(url: &str) -> String {
    format!("\x1b]8;;{url}\x1b\\")
}

pub fn hyperlink_close() -> String {
    "\x1b]8;;\x1b\\".to_string()
}

pub fn hyperlink(url: &str, label: &str) -> String {
    format!("\x1b]8;;{url}\x1b\\{label}\x1b]8;;\x1b\\")
}

/// Wrap an SGR parameter string that came from OUTSIDE the program —
/// `LS_COLORS` entries like `38;5;12` or `01;34`, a theme file, a
/// server response — into a usable escape. For colors the program picks
/// itself, use the typed helpers above instead.
/// OSC 0 window-title sequence, as a String to embed in a prompt.
pub fn title_seq(title: &str) -> String {
    format!("\x1b]0;{title}\x07")
}

/// glass's tint (OSC 7701): the whole terminal in one colour, each pixel
/// keeping its brightness, while an app shows a look of its own (gluon's
/// matrix look). None goes back to the tint the user's .glassrc asks
/// for. Other terminals ignore it.
pub fn tint_seq(rgb: Option<(u8, u8, u8)>) -> String {
    match rgb {
        Some((r, g, b)) => format!("\x1b]7701;#{r:02x}{g:02x}{b:02x}\x1b\\"),
        None => "\x1b]7701;\x1b\\".into(),
    }
}

/// glass's dim (OSC 7702): true shows the window at 20% brightness until
/// a key is pressed in it, false lifts the dim. deck sends it when its
/// session goes idle and when it works again. Other terminals ignore it.
pub fn dim_seq(on: bool) -> &'static str {
    if on {
        "\x1b]7702;1\x1b\\"
    } else {
        "\x1b]7702;0\x1b\\"
    }
}

pub fn sgr(spec: &str) -> String {
    format!("\x1b[{spec}m")
}

/// Just the "switch foreground to this 256-color" sequence, with no
/// reset. For inline switches inside a longer styled run, where a reset
/// would drop the background or attributes the caller set around it.
pub fn set_fg(color: u8) -> String {
    format!("\x1b[38;5;{color}m")
}

/// Truecolor sibling of `set_fg`.
pub fn set_fg_rgb(r: u8, g: u8, b: u8) -> String {
    format!("\x1b[38;2;{r};{g};{b}m")
}

/// Background counterpart of `set_fg`.
pub fn set_bg(color: u8) -> String {
    format!("\x1b[48;5;{color}m")
}

/// Truecolor sibling of `set_bg`.
pub fn set_bg_rgb(r: u8, g: u8, b: u8) -> String {
    format!("\x1b[48;2;{r};{g};{b}m")
}

/// A background under text that has colours of its own, such as a picked
/// row: the text keeps its colours, and each reset inside it puts the
/// background back. Ends with the background at the default (SGR 49).
pub fn under_bg(text: &str, color: u8) -> String {
    let set = set_bg(color);
    let mut out = String::with_capacity(text.len() + 32);
    out.push_str(&set);
    let mut rest = text;
    while let Some(i) = rest.find("\x1b[") {
        out.push_str(&rest[..i]);
        let seq = &rest[i..];
        let end = seq[2..].find(|c: char| !(c.is_ascii_digit() || c == ';' || c == ':')).map(|e| e + 2);
        match end {
            // An SGR run that clears the background: a full reset or SGR 49.
            Some(e) if seq.as_bytes()[e] == b'm' => {
                out.push_str(&seq[..=e]);
                if clears_bg(&seq[2..e]) {
                    out.push_str(&set);
                }
                rest = &seq[e + 1..];
            }
            // Any other sequence passes as it is.
            _ => {
                out.push_str(&seq[..2]);
                rest = &seq[2..];
            }
        }
    }
    out.push_str(rest);
    out.push_str("\x1b[49m");
    out
}

/// The background under the visible characters `from..to` of styled
/// text, its colours kept, as `under_bg` does for all of it: a selection
/// inside a coloured line. Escape sequences take no place.
pub fn under_bg_chars(text: &str, from: usize, to: usize, color: u8) -> String {
    if from >= to {
        return text.to_string();
    }
    let set = set_bg(color);
    let mut out = String::with_capacity(text.len() + 32);
    let (mut i, mut n, mut on) = (0, 0, false);
    while i < text.len() {
        if text.as_bytes()[i] == 0x1b {
            let end = esc_end(text, i);
            let seq = &text[i..end];
            out.push_str(seq);
            if on && seq.starts_with("\x1b[") && seq.ends_with('m') && clears_bg(&seq[2..seq.len() - 1]) {
                out.push_str(&set);
            }
            i = end;
            continue;
        }
        let len = text[i..].chars().next().map_or(1, char::len_utf8);
        if n == from {
            out.push_str(&set);
            on = true;
        } else if n == to {
            out.push_str("\x1b[49m");
            on = false;
        }
        out.push_str(&text[i..i + len]);
        n += 1;
        i += len;
    }
    if on {
        out.push_str("\x1b[49m");
    }
    out
}

/// An SGR run's parameters that clear the background: a reset or SGR 49.
fn clears_bg(params: &str) -> bool {
    params.split(';').any(|p| p.is_empty() || p == "0" || p == "49")
}

/// Where the escape sequence at `i` ends: CSI at its final byte, OSC at
/// BEL or ESC \, anything else after two bytes.
fn esc_end(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    match b.get(i + 1) {
        Some(b'[') => (i + 2..b.len()).find(|&j| (0x40..=0x7e).contains(&b[j])).map_or(b.len(), |j| j + 1),
        Some(b']') => (i + 2..b.len())
            .find_map(|j| match b[j] {
                0x07 => Some(j + 1),
                0x1b if b.get(j + 1) == Some(&b'\\') => Some(j + 2),
                _ => None,
            })
            .unwrap_or(b.len()),
        _ => (i + 2).min(b.len()),
    }
}

/// Return the background to the terminal default (SGR 49).
pub fn reset_bg() -> String {
    "\x1b[49m".to_string()
}

/// Return the foreground to the terminal default (SGR 39), leaving
/// background and attributes alone.
pub fn reset_fg() -> String {
    "\x1b[39m".to_string()
}

/// Parse hex color string ("#RRGGBB" or "#RGB") to (r, g, b)
pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some((r, g, b))
    } else if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
        let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
        let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
        Some((r, g, b))
    } else {
        None
    }
}

// Internal alias for backward compat within this module
fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> { parse_hex_color(hex) }

/// Convert RGB values to nearest xterm-256 color index
pub fn rgb_to_xterm(r: u8, g: u8, b: u8) -> u8 {
    // Grayscale ramp (indices 232-255)
    if r == g && g == b {
        if r < 8 { return 16; }
        if r > 248 { return 231; }
        return (((r as u16 - 8) * 24 / 247) as u8) + 232;
    }
    // 6x6x6 color cube (indices 16-231)
    16 + 36 * (r / 51) + 6 * (g / 51) + (b / 51)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_background_under_coloured_text_keeps_the_colours() {
        let row = "a\x1b[32mb\x1b[0mc\x1b[34md\x1b[39me";
        assert_eq!(
            super::under_bg(row, 238),
            "\x1b[48;5;238ma\x1b[32mb\x1b[0m\x1b[48;5;238mc\x1b[34md\x1b[39me\x1b[49m"
        );
        assert_eq!(super::under_bg("x\x1b[mY", 1), "\x1b[48;5;1mx\x1b[m\x1b[48;5;1mY\x1b[49m");
        assert_eq!(super::under_bg("plain", 2), "\x1b[48;5;2mplain\x1b[49m");
    }

    #[test]
    fn a_background_under_part_of_a_coloured_line_keeps_the_colours() {
        let set = "\x1b[48;5;238m";
        assert_eq!(
            super::under_bg_chars("ab\x1b[32mcd\x1b[0mef", 1, 4, 238),
            format!("a{set}b\x1b[32mcd\x1b[0m{set}\x1b[49mef")
        );
        // A link takes no place, and a range past the end closes at the end.
        let link = "\x1b]8;;https://x\x1b\\L\x1b]8;;\x1b\\é";
        assert_eq!(super::under_bg_chars(link, 1, 9, 1), "\x1b]8;;https://x\x1b\\L\x1b]8;;\x1b\\\x1b[48;5;1mé\x1b[49m");
        assert_eq!(super::under_bg_chars("abc", 2, 2, 1), "abc");
    }

    #[test]
    fn tint_seq_names_the_colour_or_goes_back() {
        assert_eq!(super::tint_seq(Some((0, 255, 65))), "\x1b]7701;#00ff41\x1b\\");
        assert_eq!(super::tint_seq(None), "\x1b]7701;\x1b\\");
    }

    #[test]
    fn dim_seq_turns_the_dim_on_and_off() {
        assert_eq!(super::dim_seq(true), "\x1b]7702;1\x1b\\");
        assert_eq!(super::dim_seq(false), "\x1b]7702;0\x1b\\");
    }
}
