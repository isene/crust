//! # crust - Rust TUI library
//!
//! A pane-based terminal UI library with ANSI colors, scrolling, input handling,
//! and diff-based rendering. Feature clone of rcurses (Ruby).
//!
//! ## Quick Start
//! ```no_run
//! use crust::{Crust, Pane, Input};
//!
//! fn main() {
//!     Crust::init();
//!     let (h, w) = Crust::terminal_size();
//!     let mut pane = Pane::new(1, 1, w, h - 1, 255, 0);
//!     pane.set_text("Hello from crust!");
//!     pane.refresh();
//!     let key = Input::getchr(None);
//!     Crust::cleanup();
//! }
//! ```

pub mod pane;
pub mod msglog;
pub mod popup;
pub mod input;
pub mod cursor;
pub mod style;
pub mod text;
#[cfg(not(target_os = "wasi"))]
pub mod watch;
#[cfg(not(target_os = "wasi"))]
pub mod wake;

// The terminal: crossterm, or in a web page the stand-in in web.rs.
#[cfg(not(target_os = "wasi"))]
pub(crate) use ::crossterm;
#[cfg(target_os = "wasi")]
#[path = "web.rs"]
pub(crate) mod crossterm;
#[cfg(all(test, not(target_os = "wasi")))]
#[allow(dead_code, unused_macros, unused_imports)]
mod web;

pub use pane::Pane;
pub use msglog::MessageLog;
pub use popup::Popup;
pub use input::Input;
#[cfg(not(target_os = "wasi"))]
pub use watch::Watch;
#[cfg(not(target_os = "wasi"))]
pub use wake::{Wake, Waker};
pub use cursor::seq;
pub use cursor::Cursor;

use crossterm::terminal;
use std::io::{self, Write};

/// ANSI escape regex pattern (pre-compiled equivalent)
pub const ANSI_RE: &str = "\x1b\\[[0-9;]*m";

/// Initialize crust (alternate screen, raw mode, hide cursor)
pub struct Crust;

impl Crust {
    /// The sixteen colours a bare console has, set to the suite's own.
    ///
    /// The console holds eight colours and eight bright ones, and maps
    /// every finer request down to them. The entries themselves can be
    /// any colour, so this puts our oranges and greys in the slots and
    /// the apps come out looking like themselves.
    ///
    /// Black first, then red through white, then the bright eight.
    const CONSOLE_COLOURS: [&str; 16] = [
        "0a0910", "f74c00", "78e68c", "ffb066", "5aa9e6", "c678dd", "56b6c2", "d8d6da",
        "55555f", "ff7a3d", "a8f0b4", "ffd9a0", "8cc6f0", "e0a6f0", "8ee0e8", "ffffff",
    ];

    /// Is this the Linux console, where those sixteen are all there is?
    fn on_console() -> bool {
        std::env::var("TERM").map(|t| t == "linux").unwrap_or(false)
    }

    pub fn init() {
        let mut stdout = io::stdout();
        // Started with its output thrown away (a file opener run from
        // another program does that), nobody can see this screen. It
        // would still read the terminal it was started on, and take every
        // other key from the program in view there. So the program ends.
        #[cfg(not(target_os = "wasi"))]
        if !io::IsTerminal::is_terminal(&stdout) {
            eprintln!("No terminal to draw on.");
            std::process::exit(1);
        }
        terminal::enable_raw_mode().ok();
        if Self::on_console() {
            for (i, colour) in Self::CONSOLE_COLOURS.iter().enumerate() {
                print!("\x1b]P{:X}{}", i, colour);
            }
        }
        // Alternate screen buffer
        crossterm::execute!(stdout, terminal::EnterAlternateScreen).ok();
        // Hide cursor
        crossterm::execute!(stdout, crossterm::cursor::Hide).ok();
        // Disable line wrap to prevent artifacts
        print!("\x1b[?7l");
        stdout.flush().ok();
    }

    pub fn cleanup() {
        let mut stdout = io::stdout();
        // The console's own colours back, for whatever runs next.
        if Self::on_console() {
            print!("\x1b]R");
        }
        // Re-enable line wrap
        print!("\x1b[?7h");
        // Show cursor
        crossterm::execute!(stdout, crossterm::cursor::Show).ok();
        // Leave alternate screen
        crossterm::execute!(stdout, terminal::LeaveAlternateScreen).ok();
        terminal::disable_raw_mode().ok();
        stdout.flush().ok();
    }

    pub fn terminal_size() -> (u16, u16) {
        terminal::size().unwrap_or((24, 80))
    }

    pub fn clear_screen() {
        print!("\x1b[2J\x1b[H");
        io::stdout().flush().ok();
    }

    /// Hold the terminal's paint until `end_frame`, so a screen drawn in
    /// parts (a clear, then each box) shows as one picture, with no blank
    /// screen between. A terminal without synchronized output (DECSET
    /// 2026) ignores it; glass paints anyway after a second.
    pub fn begin_frame() {
        print!("\x1b[?2026h");
    }

    /// Show the picture held since `begin_frame`.
    pub fn end_frame() {
        print!("\x1b[?2026l");
        io::stdout().flush().ok();
    }

    /// Set terminal window title via OSC escape
    pub fn set_title(title: &str) {
        print!("\x1b]0;{}\x07", title);
        io::stdout().flush().ok();
    }

    /// Announce this app's identity to the host terminal so the X11 window's
    /// `WM_NAME` and `WM_ICON_NAME` reflect the running app (not the
    /// terminal binary). Window managers that match by `WM_NAME` —
    /// e.g. CHasm's per-class assignment table — can then route Fe₂O₃
    /// TUIs to the right workspace.
    ///
    /// Emits:
    /// - `OSC 0 ; <name> ST` — sets icon name **and** window title.
    /// - `OSC 1 ; <name> ST` — sets icon name only (some terminals).
    /// - `OSC 2 ; <name> ST` — sets window title only.
    ///
    /// All three because terminals split responsibility differently; the host
    /// terminal updates `WM_NAME` from whichever it sees most recently.
    ///
    /// (When the glass terminal grows a custom OSC for `WM_CLASS`, this
    /// helper will be extended to emit it too.)
    pub fn set_app_identity(name: &str) {
        print!("\x1b]0;{}\x07", name);
        print!("\x1b]1;{}\x07", name);
        print!("\x1b]2;{}\x07", name);
        io::stdout().flush().ok();
    }

    /// Best-effort: ask the terminal for the kitty keyboard
    /// disambiguation flag so apps can distinguish modified keys
    /// (e.g. Shift+Backspace from plain Backspace, Ctrl+Tab from
    /// plain Tab). Terminals that don't grok the CSI 'u' protocol
    /// silently ignore the request and we fall back to legacy
    /// single-byte keycodes. Safe to call after `init()`.
    pub fn enable_modifier_keys() {
        use crossterm::event::{KeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
        let _ = crossterm::execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES),
        );
    }

    /// Ask the terminal to send Ctrl+Shift+letter apart from Ctrl+letter
    /// (kitty keyboard protocol, flags 1 and 4, as Claude Code asks), so
    /// they read as "C-S-W" and "C-W". Terminals without the protocol
    /// ignore it, and both read as "C-W". Pop with `disable_modifier_keys`.
    pub fn enable_ctrl_shift_keys() {
        use crossterm::event::{KeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
        let _ = crossterm::execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS),
        );
    }

    /// Ask the terminal to report key releases and repeats as well as
    /// presses (kitty keyboard protocol, flags 1 and 2). Terminals
    /// without the protocol ignore it. Read them with
    /// [`input::Input::event_ms`]; pop with `disable_modifier_keys`.
    pub fn enable_key_release() {
        use crossterm::event::{KeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
        let _ = crossterm::execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_EVENT_TYPES),
        );
    }

    /// True when the terminal reports key releases: asked with `CSI ? u`,
    /// it answers within 100 ms with flag 2 set. Call right after
    /// `enable_key_release`, before the first key is read: the reply is
    /// read straight from the terminal, and a key typed in that window
    /// is dropped. crossterm's own check is not used, because it then
    /// waits without a timeout for a device-attributes reply that not
    /// every terminal sends.
    pub fn supports_key_release() -> bool {
        // A web page reports keys its own way, never releases.
        #[cfg(target_os = "wasi")]
        return false;
        #[cfg(not(target_os = "wasi"))]
        Self::key_release_reply()
    }

    #[cfg(not(target_os = "wasi"))]
    fn key_release_reply() -> bool {
        let mut out = io::stdout();
        if out.write_all(b"\x1b[?u").and_then(|_| out.flush()).is_err() { return false; }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);
        let mut got = Vec::new();
        let mut buf = [0u8; 64];
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() { return false; }
            let mut fd = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut fd, 1, left.as_millis() as i32) } <= 0 { return false; }
            let n = unsafe { libc::read(0, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 { return false; }
            got.extend_from_slice(&buf[..n as usize]);
            // The reply is ESC [ ? <flags> u.
            let Some(p) = got.windows(3).position(|w| w == b"\x1b[?") else { continue };
            let Some(e) = got[p + 3..].iter().position(|&b| b == b'u') else { continue };
            let flags: u32 = std::str::from_utf8(&got[p + 3..p + 3 + e]).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
            return flags & 2 != 0;
        }
    }

    /// Companion to `enable_modifier_keys`; call before `cleanup()`
    /// so the terminal returns to legacy keyboard mode for whatever
    /// runs next in the same session.
    pub fn disable_modifier_keys() {
        use crossterm::event::PopKeyboardEnhancementFlags;
        let _ = crossterm::execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }

    /// Tell the terminal the shell's working directory (OSC 7), so it
    /// can open new tabs in the same place. `host` may be empty.
    pub fn set_cwd(host: &str, path: &str) {
        print!("\x1b]7;file://{host}{path}\x1b\\");
        io::stdout().flush().ok();
    }

    /// Paint the terminal's whole background in `hex` ("#rrggbb", OSC 11),
    /// as prism does to preview a colour. `reset_background` brings the
    /// terminal's own colour back (OSC 111). A terminal without them
    /// ignores both.
    pub fn set_background(hex: &str) {
        print!("\x1b]11;{hex}\x07");
        io::stdout().flush().ok();
    }

    /// The terminal's own background again, after `set_background`.
    pub fn reset_background() {
        print!("\x1b]111\x07");
        io::stdout().flush().ok();
    }

    /// Ask the terminal to say when its window stops being the one in
    /// front, and when it is in front again (DECSET 1004). The reports
    /// arrive from [`input::Input::getchr`] and `event_ms` as "FOCUS_OUT" and
    /// "FOCUS_IN"; a terminal without them ignores the request. A program
    /// that shows something moving uses this to stand still while nobody
    /// looks. Turn it off with `disable_focus_reports` before `cleanup`,
    /// or the shell that runs next gets the reports as typed text.
    pub fn enable_focus_reports() {
        use crossterm::event::EnableFocusChange;
        let _ = crossterm::execute!(io::stdout(), EnableFocusChange);
    }

    /// Focus reports off again.
    pub fn disable_focus_reports() {
        use crossterm::event::DisableFocusChange;
        let _ = crossterm::execute!(io::stdout(), DisableFocusChange);
    }

    /// Bracketed paste on: pasted text arrives as one `Input::getchr`
    /// event (`"PASTE\0<text>"`) instead of a burst of keystrokes.
    pub fn enable_bracketed_paste() {
        use crossterm::event::EnableBracketedPaste;
        let _ = crossterm::execute!(io::stdout(), EnableBracketedPaste);
    }

    /// Bracketed paste off. Hand the terminal back in its normal mode
    /// before spawning a child that reads stdin itself (an editor, a
    /// `claude` session), then re-enable it on return.
    pub fn disable_bracketed_paste() {
        use crossterm::event::DisableBracketedPaste;
        let _ = crossterm::execute!(io::stdout(), DisableBracketedPaste);
    }
}

/// Base64 encode bytes (used by OSC 52 clipboard, Kitty protocol, etc.)
pub fn base64_encode(data: &[u8]) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        result.push(CHARS[(n >> 18 & 63) as usize] as char);
        result.push(CHARS[(n >> 12 & 63) as usize] as char);
        if chunk.len() > 1 { result.push(CHARS[(n >> 6 & 63) as usize] as char); } else { result.push('='); }
        if chunk.len() > 2 { result.push(CHARS[(n & 63) as usize] as char); } else { result.push('='); }
    }
    result
}

/// Copy text to clipboard via OSC 52 escape sequence.
/// Works in wezterm, kitty, xterm, and other modern terminals.
/// Also tries xclip as a non-blocking fallback.
/// `selection`: "clipboard" (default) or "primary".
pub fn clipboard_copy(text: &str, selection: &str) {
    let sel_code = if selection == "primary" { "p" } else { "c" };
    let encoded = base64_encode(text.as_bytes());
    print!("\x1b]52;{};{}\x07", sel_code, encoded);
    io::stdout().flush().ok();

    // glass handles OSC 52 itself and holds the selection as long as the
    // window lives. Spawning xclip under it took the selection straight
    // back from glass and then died with the app's pty, so the copy was
    // lost. glass sets TERM=xterm-kitty for its children, and kitty itself
    // handles OSC 52 as well, so that TERM means the sequence above was
    // enough. (_GLASS_ID is accepted too, should glass start exporting
    // it.) The helper stays as the fallback for terminals without OSC 52.
    let term = std::env::var("TERM").unwrap_or_default();
    if term == "xterm-kitty" || std::env::var_os("_GLASS_ID").is_some() {
        return;
    }
    // xclip under setsid: it serves the selection until another owner
    // appears, and in the caller's pty session it died of the SIGHUP the
    // caller's exit sends, so a copy made just before quitting was lost.
    // A web page starts no programs.
    #[cfg(not(target_os = "wasi"))]
    {
    let sel_arg = if selection == "primary" { "primary" } else { "clipboard" };
    if let Ok(mut child) = std::process::Command::new("setsid")
        .args(["xclip", "-selection", sel_arg])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        if let Some(ref mut stdin) = child.stdin {
            let _ = io::Write::write_all(stdin, text.as_bytes());
        }
        std::thread::spawn(move || { let _ = child.wait(); });
    }
    }
}

/// Shell-escape a string (single-quote wrapping with quote escaping)
pub fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The suite's Ctrl+A: hand the terminal to an interactive `claude`
/// session about what is on screen, and take it back when it ends.
///
/// `intro` says where the user is and what they look at. `context` (the
/// page, the message, the element) goes to a file only the user can
/// read, named in the opening prompt, so a long text never floods the
/// command line; the file goes when the session ends.
///
/// Returns false when `claude` would not start. The caller repaints
/// afterwards, and turns bracketed paste back on if it uses it.
pub fn claude_session(app: &str, intro: &str, context: &str) -> bool {
    // A web page has no claude to start, and no files.
    #[cfg(target_os = "wasi")]
    {
        let _ = (app, intro, context);
        false
    }
    #[cfg(not(target_os = "wasi"))]
    claude_run(app, intro, context)
}

/// Whether a `claude` program can run here. A web page has none.
pub const CLAUDE: bool = cfg!(not(target_os = "wasi"));

/// Key help as this build can honour it. In a web page, where no `claude`
/// can run, the lines and the ` · ` items that name Claude go. Everywhere
/// else the text comes back as it is.
pub fn key_help<'a>(text: impl Into<std::borrow::Cow<'a, str>>) -> std::borrow::Cow<'a, str> {
    let text = text.into();
    #[cfg(target_os = "wasi")]
    {
        std::borrow::Cow::Owned(no_claude(&text))
    }
    #[cfg(not(target_os = "wasi"))]
    text
}

#[cfg(any(test, target_os = "wasi"))]
fn no_claude(text: &str) -> String {
    let names = |s: &str| s.contains("laude");
    let mut out: Vec<String> = Vec::new();
    let mut cut = false;
    for line in text.split('\n') {
        if !names(line) {
            // A paragraph that went leaves one blank line behind, not two.
            let blank = |l: &str| l.trim().is_empty();
            if !(cut && blank(line) && out.last().is_some_and(|l| blank(l))) {
                out.push(line.to_string());
            }
            cut = false;
        } else if line.contains(" · ") {
            out.push(line.split(" · ").filter(|item| !names(item)).collect::<Vec<_>>().join(" · "));
        } else {
            cut = true;
        }
    }
    out.join("\n")
}

#[cfg(not(target_os = "wasi"))]
fn claude_run(app: &str, intro: &str, context: &str) -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::env::temp_dir().join(format!("{}-claude-{}.txt", app, std::process::id()));
    let _ = std::fs::remove_file(&file);
    let wrote = !context.trim().is_empty()
        && std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&file)
            .and_then(|mut f| f.write_all(context.as_bytes()))
            .is_ok();
    let prompt = claude_prompt(app, intro, if wrote { Some(&file) } else { None });
    Crust::disable_bracketed_paste();
    Crust::cleanup();
    Crust::clear_screen();
    let started = std::process::Command::new("claude").arg(&prompt).status().is_ok();
    Crust::init();
    Crust::set_app_identity(app);
    let _ = std::fs::remove_file(&file);
    started
}

#[cfg(not(target_os = "wasi"))]
fn claude_prompt(app: &str, intro: &str, file: Option<&std::path::Path>) -> String {
    let mut p = intro.trim().to_string();
    if let Some(f) = file {
        p.push_str(&format!(" What is on my screen is in {}: read it first.", f.display()));
    }
    p.push_str(&format!(
        " Answer briefly, and ask what I want to know if I have not said. /exit takes me back to {}.",
        app
    ));
    p
}

/// Strip ANSI escape sequences from a string
pub fn strip_ansi(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut in_escape = false;
    let mut in_csi = false;
    let mut in_osc = false;
    let mut osc_saw_esc = false;
    for ch in s.chars() {
        if in_osc {
            // OSC terminated by BEL (\x07) or ST (\x1b\\)
            if ch == '\x07' {
                in_osc = false;
            } else if osc_saw_esc {
                // Any char after ESC ends the OSC (expected \\)
                in_osc = false;
                osc_saw_esc = false;
            } else if ch == '\x1b' {
                osc_saw_esc = true;
            }
            continue;
        }
        if in_escape {
            if ch == '[' {
                in_csi = true;
                in_escape = false;
            } else if ch == ']' {
                in_osc = true;
                in_escape = false;
            } else {
                in_escape = false;
                // Non-CSI/OSC escape: skip this char too
            }
            continue;
        }
        if in_csi {
            if ch.is_ascii_alphabetic() {
                in_csi = false;
            }
            continue;
        }
        if ch == '\x1b' {
            in_escape = true;
            continue;
        }
        result.push(ch);
    }
    result
}

/// Per-character cell width matching glass's actual rendering rules.
///
/// unicode-width's defaults disagree with glass on a handful of cases
/// because glass widens specific BMP codepoints to handle their
/// VS16-emoji-presentation form (e.g. ⚠ U+26A0 → 2 cells), and forces
/// every non-BMP routed codepoint to wide (e.g. regional indicator
/// 🇺🇸 = 2+2 = 4 cells, where unicode-width would give 1+1 = 2).
///
/// When crust's wrap/truncate/pad logic uses unicode-width directly,
/// any mismatch with glass causes a line to render one or more cells
/// wider than crust expected — overflowing into the right border or
/// the next pane and leaving rendering gaps after a redraw. This
/// function brings the counting back in sync.
pub fn cell_width(c: char) -> usize {
    let cp = c as u32;
    // All non-BMP codepoints render 2 cells in glass (anything routed
    // to put_emoji is forced wide there). Matches all common emoji
    // ranges (1F300+, 1F600+, 1F680+, 1F900+, 1FA00+) and notably
    // regional indicators (1F1E6..1F1FF) which unicode-width gives 1.
    if cp > 0xFFFF {
        return 2;
    }
    // BMP emoji ranges that glass routes through put_emoji + is_wide_bmp:
    //   2300..23FF, 2600..27BF, 2B00..2BFF
    // Inside those, glass returns 2 if codepoint is in wide_bmp_ranges,
    // else 1. Outside those, glass uses the text path (1 cell for
    // anything narrow, ambiguous, or neutral).
    let in_emoji_range = matches!(
        cp,
        0x2300..=0x23FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF
    );
    if in_emoji_range {
        return if is_glass_wide_bmp(cp) { 2 } else { 1 };
    }
    use unicode_width::UnicodeWidthChar;
    UnicodeWidthChar::width(c).unwrap_or(0)
}

/// Mirror of glass.asm's wide_bmp_ranges table, restricted to the
/// codepoints that actually fall inside one of glass's emoji-routing
/// ranges (entries outside those ranges are dead code in glass and
/// would mismatch — for those, fall through to unicode-width).
fn is_glass_wide_bmp(cp: u32) -> bool {
    matches!(cp,
        // 2300..23FF: Misc Technical
        0x231A..=0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 |
        // 2600..27BF: Misc Symbols + Dingbats
        0x2614..=0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 |
        0x26A0 | 0x26A1 | 0x26AA..=0x26AB | 0x26BD..=0x26BE |
        0x26C4..=0x26C5 | 0x26CE | 0x26D4 | 0x26EA |
        0x26F2..=0x26F3 | 0x26F5 | 0x26FA | 0x26FD |
        0x2705 | 0x270A..=0x270B | 0x2728 | 0x274C | 0x274E |
        0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 |
        0x27B0 | 0x27BF |
        // 2B00..2BFF: Misc Symbols and Arrows
        0x2B05..=0x2B07 | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55
    )
}

/// Calculate visible display width of a string (excluding ANSI, handling Unicode)
///
/// `cell_width` is per-char and can't see a trailing presentation
/// selector or ZWJ. Glass *can*: it does VS16 lookahead and assembles
/// ZWJ runs, drawing the whole emoji grapheme as ONE 2-cell glyph
/// (glass.asm `.vtp_zw_done`). So we collapse the same two cases here,
/// or the count drifts from what glass paints and shifts table borders
/// / padding on any row containing such an emoji:
///   • `BASE + U+FE0F` (VS16) → 2 cells, even for a BMP base not in
///     `is_glass_wide_bmp` (e.g. ✈ U+2708 → ✈️, counted 1 by cell_width).
///   • `BASE [VS16] (ZWJ BASE [VS16])+` → 2 cells total, not once per
///     component (families/professions, 🐻‍❄️ would otherwise count 4–6).
/// Plain text pays nothing extra: the peek caches the next char that
/// `next()` would decode anyway, so each char is still decoded once.
pub fn display_width(s: &str) -> usize {
    let stripped = strip_ansi(s);
    let mut walker = WidthWalker::new();
    stripped.chars().map(|c| walker.push(c)).sum()
}

/// Streaming counterpart of `display_width`: feed chars one at a time,
/// get back the cells each char ADDS. Applies the same VS16/ZWJ cluster
/// collapsing, so per-char walkers (wrap and cursor math in apps) stay
/// in sync with `display_width`'s totals. `display_width` itself is
/// built on this, making it the single width authority.
///
/// Apps that walk chars for cursor/wrap math must use this instead of
/// `cell_width(c)` per char: a lone `cell_width` can't see that a VS16
/// upgrades its base to 2 cells or that a ZWJ run renders as ONE glyph.
#[derive(Default)]
pub struct WidthWalker {
    cluster_w: usize,  // cells reported so far for the open cluster
    open: bool,        // a base char has started a cluster
    zwj_pending: bool, // last char was ZWJ — next char joins for free
}

impl WidthWalker {
    pub fn new() -> Self {
        Self::default()
    }

    /// True if `c` would extend the current cluster rather than start a
    /// glyph of its own. Call BEFORE `push` — wrap logic must never
    /// break a line on a continuation char.
    pub fn is_continuation(&self, c: char) -> bool {
        self.zwj_pending || (self.open && (c == '\u{FE0F}' || c == '\u{200D}'))
    }

    /// Cells `c` adds on top of what the cluster already counted.
    pub fn push(&mut self, c: char) -> usize {
        if self.zwj_pending {
            // Joined base — already paid for by the ZWJ upgrade.
            self.zwj_pending = false;
            return 0;
        }
        match c {
            // VS16 forces the emoji form: the whole cluster becomes 2.
            '\u{FE0F}' if self.open => {
                let add = 2usize.saturating_sub(self.cluster_w);
                self.cluster_w = 2;
                add
            }
            // ZWJ: the joined run renders as one 2-cell glyph.
            '\u{200D}' if self.open => {
                let add = 2usize.saturating_sub(self.cluster_w);
                self.cluster_w = 2;
                self.zwj_pending = true;
                add
            }
            _ => {
                let w = cell_width(c);
                self.cluster_w = w;
                self.open = true;
                w
            }
        }
    }
}

/// Left-align `s` in `width` cells, padding with spaces by DISPLAY
/// width (ANSI- and emoji-aware). `format!("{:<w$}", s)` pads by char
/// count, which drifts one cell for every VS16-carrying emoji (2 chars,
/// 2 cells) — use this wherever glyphs can appear.
pub fn pad_display(s: &str, width: usize) -> String {
    let w = display_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{}{}", s, " ".repeat(width - w))
    }
}

/// Truncate a string to max_width visible characters, preserving ANSI codes.
/// Appends an ellipsis "…" marker when actual truncation happens so the
/// reader can see the line was cut. If the input already fits in max_width,
/// returns it unchanged (plus a color reset). Like rcurses' shorten method.
pub fn truncate_ansi(s: &str, max_width: usize) -> String {
    // If the whole string already fits, no marker needed.
    if display_width(s) <= max_width {
        let mut out = s.to_string();
        out.push_str("\x1b[0m");
        return out;
    }

    // Reserve one visible column for the "…" marker, but only if the pane
    // is at least 2 cols wide. For 1-col panes we just hard-cut.
    let target = if max_width >= 2 { max_width - 1 } else { max_width };

    let mut result = String::new();
    let mut visible = 0;
    let mut in_escape = false;
    let mut in_csi = false;
    let mut in_osc = false;
    let mut osc_saw_esc = false;
    // Track whether an OSC 8 hyperlink is currently open so we can close
    // it before the SGR reset — otherwise the hyperlink state leaks past
    // this line and kitty's url_style underline bleeds into every cell
    // that follows (including unrelated panes).
    let mut osc8_open = false;
    let mut osc_accum = String::new();

    for ch in s.chars() {
        if in_osc {
            result.push(ch);
            if ch == '\x07' || osc_saw_esc {
                // OSC terminated. If body starts with `8;`, update OSC 8
                // open/closed state from the URL field.
                if let Some(rest) = osc_accum.strip_prefix("8;") {
                    if let Some(sep) = rest.find(';') {
                        let url = &rest[sep + 1..];
                        osc8_open = !url.is_empty();
                    }
                }
                in_osc = false;
                osc_saw_esc = false;
                osc_accum.clear();
            } else if ch == '\x1b' {
                osc_saw_esc = true;
            } else {
                osc_accum.push(ch);
            }
            continue;
        }
        if in_escape {
            result.push(ch);
            if ch == '[' {
                in_csi = true;
                in_escape = false;
            } else if ch == ']' {
                in_osc = true;
                in_escape = false;
                osc_accum.clear();
            } else {
                in_escape = false;
            }
            continue;
        }
        if in_csi {
            result.push(ch);
            if ch.is_ascii_alphabetic() {
                in_csi = false;
            }
            continue;
        }
        if ch == '\x1b' {
            in_escape = true;
            result.push(ch);
            continue;
        }
        let w = cell_width(ch);
        if visible + w > target {
            break;
        }
        visible += w;
        result.push(ch);
    }
    if max_width >= 2 {
        result.push('\u{2026}'); // ellipsis
    }
    // If truncation cut a line while an OSC 8 hyperlink was still open,
    // close it explicitly — \x1b[0m does NOT close OSC 8 state, and
    // leaving it open makes kitty underline every cell that follows.
    if osc8_open {
        result.push_str("\x1b]8;;\x1b\\");
    }
    // Close with reset to prevent color bleeding
    result.push_str("\x1b[0m");
    result
}

/// True once a new build has replaced the program file this copy runs
/// from: Linux then marks the running copy " (deleted)". One readlink per
/// call until it fires, none after. False where there is no /proc.
pub fn rebuilt() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static OLD: AtomicBool = AtomicBool::new(false);
    if OLD.load(Ordering::Relaxed) {
        return true;
    }
    let old = std::fs::read_link("/proc/self/exe").is_ok_and(|p| p.to_string_lossy().ends_with(" (deleted)"));
    if old {
        OLD.store(true, Ordering::Relaxed);
    }
    old
}

/// The version for the right end of an app's bottom bar, as every Fe2O3
/// app shows it: "galaxy v0.1.3 " in dim grey, or "galaxy v0.1.3 is old:
/// restart " in bold amber once a rebuild has replaced the running copy.
pub fn version_tag(app: &str, version: &str) -> String {
    if rebuilt() {
        style::bold(&style::fg(&format!("{app} v{version} is old: restart "), 208))
    } else {
        style::dim(&format!("{app} v{version} "))
    }
}

/// A bar's text with the app's version tag at its right end: the text is
/// cut to leave room, then padded so the tag ends at column `cols`.
pub fn with_version(text: &str, cols: usize, app: &str, version: &str) -> String {
    let tag = version_tag(app, version);
    let tw = display_width(&tag);
    let mut cut = truncate_ansi(text, cols.saturating_sub(tw + 1));
    // A plain text needs no closing reset, and that reset would also end a
    // background the caller puts around the whole bar (yank's tabs).
    if !text.contains('\x1b') && cut.ends_with(style::RESET) {
        cut.truncate(cut.len() - style::RESET.len());
    }
    let text = cut;
    let pad = cols.saturating_sub(display_width(&text) + tw);
    format!("{text}{}{tag}", " ".repeat(pad))
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn the_version_tag_names_the_app() {
        assert!(!rebuilt(), "a test runs from the file it was built to");
        assert_eq!(strip_ansi(&version_tag("galaxy", "0.1.3")), "galaxy v0.1.3 ");
    }

    #[test]
    fn the_version_ends_the_bar() {
        assert_eq!(strip_ansi(&with_version("q quit", 24, "moon", "0.2.0")), "q quit      moon v0.2.0 ");
        let cut = strip_ansi(&with_version("a long line of keys", 16, "moon", "0.2.0"));
        assert_eq!(display_width(&cut), 16);
        assert!(cut.starts_with("a ") && cut.ends_with(" moon v0.2.0 "));
    }

    #[test]
    fn a_plain_bar_keeps_the_callers_background() {
        for text in ["q quit", "a long line of keys"] {
            assert!(!with_version(text, 16, "moon", "0.2.0").contains(style::RESET), "{text}");
        }
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;

    #[test]
    fn vs16_upgrades_narrow_base() {
        assert_eq!(display_width("✏️"), 2); // U+270F + VS16
        assert_eq!(display_width("⛏️"), 2); // U+26CF + VS16
        assert_eq!(display_width("🗝️"), 2); // non-BMP + VS16 (already wide)
        assert_eq!(display_width("🔒"), 2); // plain wide, no VS16
    }

    #[test]
    fn zwj_run_is_one_glyph() {
        assert_eq!(display_width("👨‍👩‍👧"), 2);
        assert_eq!(display_width("🐻‍❄️"), 2);
    }

    #[test]
    fn walker_matches_display_width() {
        for s in ["✏️x", "a⛏️b", "🔒🔓", "👨‍👩‍👧 fam", "plain text"] {
            let mut w = WidthWalker::new();
            let total: usize = s.chars().map(|c| w.push(c)).sum();
            assert_eq!(total, display_width(s), "mismatch for {s:?}");
        }
    }

    #[test]
    fn pad_display_pads_by_cells() {
        // Both are 2 cells → identical padded width, regardless of
        // char count (✏️ is 2 chars, 🔒 is 1).
        assert_eq!(display_width(&pad_display("✏️", 4)), 4);
        assert_eq!(display_width(&pad_display("🔒", 4)), 4);
    }
}

#[cfg(test)]
mod claude_tests {
    use super::*;

    #[test]
    fn the_prompt_names_the_screen_file_and_the_way_back() {
        let p = claude_prompt("astro", "I am looking at M13 in astro.", Some(std::path::Path::new("/tmp/astro-claude-1.txt")));
        assert!(p.starts_with("I am looking at M13 in astro. What is on my screen is in /tmp/astro-claude-1.txt: read it first."));
        assert!(p.ends_with("/exit takes me back to astro."));
        assert!(!claude_prompt("x", "Hi.", None).contains("read it first"), "no file, no mention of one");
    }

    #[test]
    fn key_help_is_untouched_where_claude_runs() {
        let footer = "/ find · c claude · ? help · q";
        assert_eq!(key_help(footer), footer);
        assert!(CLAUDE);
    }

    #[test]
    fn a_web_page_loses_the_claude_keys_and_nothing_else() {
        assert_eq!(no_claude("/ find · c claude · ? help · q"), "/ find · ? help · q");
        assert_eq!(no_claude("five at a time · Ctrl+A Claude · q quits"), "five at a time · q quits");
        let help = "  / find\n  c  ask Claude about this star\n  Ctrl-A  a full Claude session\n  q  quit\n";
        assert_eq!(no_claude(help), "  / find\n  q  quit\n");
        assert_eq!(no_claude("keys\n\nThe Claude view runs claude.\nClaude starts afresh.\n\nMore."), "keys\n\nMore.");
        assert_eq!(key_help(String::from("q quits")), "q quits");
    }
}
