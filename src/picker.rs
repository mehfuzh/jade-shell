//! Banner and the interactive theme picker.

use crate::render;
use crate::theme::Theme;
use std::io::{self, IsTerminal, Read, Write};
use std::process::{Child, Command, Stdio};

/// The banner uses palette colors 2 and 6, so it follows the live preview.
pub fn welcome(theme_count: usize) {
    let (green, teal, dim, reset) = if io::stdout().is_terminal() {
        ("\x1b[38;5;2m", "\x1b[38;5;6m", "\x1b[2m", "\x1b[0m")
    } else {
        ("", "", "", "")
    };
    println!(
        "
{green}       ██╗ █████╗ ██████╗ ███████╗{reset}
{green}       ██║██╔══██╗██╔══██╗██╔════╝{reset}
{green}       ██║███████║██║  ██║█████╗{reset}
{green}  ██   ██║██╔══██║██║  ██║██╔══╝{reset}
{green}  ╚█████╔╝██║  ██║██████╔╝███████╗{reset}
{green}   ╚════╝ ╚═╝  ╚═╝╚═════╝ ╚══════╝{reset}

  {teal}▄▄ S H E L L ▄▄{reset}{dim}  terminal makeover system  v{version}{reset}
  {dim}┌────────────────────────────────────────────┐{reset}
  {dim}│{reset} {teal}READY.{reset} kitty · starship · hack nerd font   {dim}│{reset}
  {dim}│{reset} {theme_count} hand-tuned themes · signature OSAKA JADE {dim}│{reset}
  {dim}└────────────────────────────────────────────┘{reset}

  {teal}▸ ROADMAP{reset}  Nord theme · Catppuccin palette fixes
  {dim}  outlines: tasks/nord-theme.md · tasks/catppuccin-fixes.md{reset}
  {dim}  tracker:  github.com/mehfuzh/jade-shell/issues{reset}
",
        version = env!("CARGO_PKG_VERSION"),
    );
}

#[derive(Debug, PartialEq)]
enum Key {
    Up,
    Down,
    Enter,
    Cancel,
    Other,
}

/// `seq` is one key press: a single byte, or a whole escape sequence.
fn decode(seq: &[u8]) -> Key {
    match seq {
        b"k" => Key::Up,
        b"j" => Key::Down,
        b"\r" | b"\n" => Key::Enter,
        b"q" | b"\x03" | b"\x1b" => Key::Cancel,
        // ESC [ A, ESC O A, or with modifiers: ESC [ 1 ; 5 A
        [0x1b, b'[' | b'O', .., b'A'] => Key::Up,
        [0x1b, b'[' | b'O', .., b'B'] => Key::Down,
        _ => Key::Other,
    }
}

fn stty(args: &[&str]) -> io::Result<String> {
    let out = Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other("stty failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Raw keyboard input with a hidden cursor; undone on drop. Signals are off
/// too, so Ctrl-C arrives as a key and can't leave the terminal broken.
struct RawMode {
    saved: String,
}

impl RawMode {
    fn new() -> io::Result<Self> {
        let raw = RawMode {
            saved: stty(&["-g"])?,
        };
        stty(&["-echo", "-icanon", "-isig", "min", "1", "time", "0"])?;
        print!("\x1b[?25l");
        Ok(raw)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = stty(&[&self.saved]);
        print!("\x1b[?25h");
        let _ = io::stdout().flush();
    }
}

fn read_key() -> io::Result<Key> {
    let mut stdin = io::stdin().lock();
    let mut byte = [0u8; 1];
    if stdin.read(&mut byte)? == 0 {
        return Ok(Key::Cancel);
    }
    let mut seq = vec![byte[0]];
    if byte[0] == 0x1b {
        // Read the rest of the sequence. A bare Esc has no more bytes, so
        // let the terminal give up after 0.1 s.
        stty(&["min", "0", "time", "1"])?;
        while stdin.read(&mut byte)? == 1 {
            seq.push(byte[0]);
            let introducer = seq.len() == 2 && matches!(byte[0], b'[' | b'O');
            if !introducer && (byte[0].is_ascii_alphabetic() || byte[0] == b'~') {
                break;
            }
        }
        stty(&["min", "1", "time", "0"])?;
    }
    Ok(decode(&seq))
}

/// A short macOS system sound per theme flip. Stops the previous one first,
/// so they never stack up.
#[derive(Default)]
struct Blip(Option<Child>);

impl Blip {
    fn stop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn play(&mut self) {
        self.stop();
        self.0 = Command::new("/usr/bin/afplay")
            .arg("/System/Library/Sounds/Tink.aiff")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
    }
}

/// Let the user pick a theme; `None` means cancelled. Needs a terminal on
/// stdin and stdout.
pub fn pick<'a>(themes: &'a [Theme], default: &str) -> io::Result<Option<&'a Theme>> {
    let mut selected = themes.iter().position(|t| t.name == default).unwrap_or(0);
    let mut blip = Blip::default();
    let _raw = RawMode::new()?;

    welcome(themes.len());
    println!("Choose a theme (↑/↓ or j/k previews live · Enter applies · q cancels):");
    loop {
        for (i, t) in themes.iter().enumerate() {
            let label = format!("{:<20} {}", t.name, t.description);
            if i == selected {
                println!("\x1b[2K  \x1b[1;32m❯ {label}\x1b[0m");
            } else {
                println!("\x1b[2K    {label}");
            }
        }
        io::stdout().flush()?;

        let step = match read_key()? {
            Key::Up => themes.len() - 1,
            Key::Down => 1,
            Key::Enter => return Ok(Some(&themes[selected])),
            Key::Cancel => {
                blip.stop();
                print!("{}", render::PREVIEW_RESET);
                return Ok(None);
            }
            Key::Other => 0,
        };
        if step != 0 {
            selected = (selected + step) % themes.len();
            print!("{}", render::preview(&themes[selected]));
            blip.play();
        }
        print!("\x1b[{}A", themes.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_keys() {
        for up in [&b"k"[..], b"\x1b[A", b"\x1bOA", b"\x1b[1;5A"] {
            assert_eq!(decode(up), Key::Up);
        }
        for down in [&b"j"[..], b"\x1b[B", b"\x1bOB", b"\x1b[1;2B"] {
            assert_eq!(decode(down), Key::Down);
        }
        assert_eq!(decode(b"\n"), Key::Enter);
        for cancel in [&b"q"[..], b"\x1b", b"\x03"] {
            assert_eq!(decode(cancel), Key::Cancel);
        }
        for other in [&b"x"[..], b"\x1b[C", b"\x1b[3~", b"A"] {
            assert_eq!(decode(other), Key::Other);
        }
    }
}
