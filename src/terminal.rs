use std::io;
use std::process::{Command, Stdio};
use std::{fs::File};

use crate::keys::Key;

pub struct RawTerminal {
    stty_state: String,
    alt_screen: bool,
}

impl RawTerminal {
    pub fn enter() -> io::Result<Self> {
        let stty_state = run_stty_capture(&["-g"])?;
        run_stty(&["raw", "-echo", "min", "0", "time", "1"])?;
        Ok(Self {
            stty_state,
            alt_screen: false,
        })
    }

    pub fn enable_alt_screen(&mut self) {
        if self.alt_screen {
            return;
        }
        print!("\x1b[?1049h");
        self.alt_screen = true;
    }

    pub fn disable_alt_screen(&mut self) {
        if !self.alt_screen {
            return;
        }
        print!("\x1b[?1049l");
        self.alt_screen = false;
    }

    pub fn size(&self) -> (usize, usize) {
        if let Ok(s) = run_stty_capture(&["size"]) {
            let mut parts = s.split_whitespace();
            if let (Some(r), Some(c)) = (parts.next(), parts.next()) {
                if let (Ok(rows), Ok(cols)) = (r.parse::<usize>(), c.parse::<usize>()) {
                    if rows > 0 && cols > 0 {
                        return (rows, cols);
                    }
                }
            }
        }
        let rows = std::env::var("LINES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(24);
        let cols = std::env::var("COLUMNS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(80);
        (rows, cols)
    }
}

impl Drop for RawTerminal {
    fn drop(&mut self) {
        self.disable_alt_screen();
        let _ = run_stty(&[self.stty_state.trim()]);
    }
}

fn run_stty(args: &[&str]) -> io::Result<()> {
    let tty = File::open("/dev/tty")?;
    let status = Command::new("stty")
        .args(args)
        .stdin(Stdio::from(tty))
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Other,
            format!("stty {:?} failed", args),
        ))
    }
}

fn run_stty_capture(args: &[&str]) -> io::Result<String> {
    let tty = File::open("/dev/tty")?;
    let out = Command::new("stty")
        .args(args)
        .stdin(Stdio::from(tty))
        .output()?;
    if !out.status.success() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("stty {:?} failed", args),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[derive(Default)]
pub struct ByteDecoder {
    state: DecodeState,
    utf8_buf: Vec<u8>,
}

#[derive(Default)]
enum DecodeState {
    #[default]
    Ground,
    Esc,
    Csi(Vec<u8>),
}

impl ByteDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_bytes(&mut self, bytes: &[u8]) -> Vec<Key> {
        let mut out = Vec::new();
        for &b in bytes {
            self.feed_byte(b, &mut out);
        }
        out
    }

    pub fn flush_pending(&mut self) -> Vec<Key> {
        let mut out = Vec::new();
        if matches!(self.state, DecodeState::Esc) {
            self.state = DecodeState::Ground;
            out.push(Key::Esc);
        }
        out
    }

    fn feed_byte(&mut self, b: u8, out: &mut Vec<Key>) {
        match &mut self.state {
            DecodeState::Ground => self.feed_ground(b, out),
            DecodeState::Esc => {
                if b == b'[' {
                    self.state = DecodeState::Csi(Vec::new());
                } else {
                    out.push(Key::Esc);
                    self.state = DecodeState::Ground;
                    self.feed_ground(b, out);
                }
            }
            DecodeState::Csi(bytes) => {
                bytes.push(b);
                if let Some(key) = parse_csi(bytes) {
                    out.push(key);
                    self.state = DecodeState::Ground;
                } else if bytes.len() > 8 {
                    self.state = DecodeState::Ground;
                }
            }
        }
    }

    fn feed_ground(&mut self, b: u8, out: &mut Vec<Key>) {
        match b {
            0x1b => {
                self.flush_utf8(out);
                self.state = DecodeState::Esc;
            }
            b'\r' | b'\n' => {
                self.flush_utf8(out);
                out.push(Key::Enter);
            }
            0x7f | 0x08 => {
                self.flush_utf8(out);
                out.push(Key::Backspace);
            }
            b'\t' => {
                self.flush_utf8(out);
                out.push(Key::Tab);
            }
            0x01..=0x1a => {
                self.flush_utf8(out);
                let ch = ((b - 1) + b'a') as char;
                out.push(Key::Ctrl(ch));
            }
            0x1c => {
                self.flush_utf8(out);
                out.push(Key::Ctrl('\\'));
            }
            0x1d => {
                self.flush_utf8(out);
                out.push(Key::Ctrl(']'));
            }
            0x1e => {
                self.flush_utf8(out);
                out.push(Key::Ctrl('^'));
            }
            0x1f => {
                self.flush_utf8(out);
                out.push(Key::Ctrl('_'));
            }
            0x20..=0x7e => {
                self.flush_utf8(out);
                out.push(Key::Char(b as char));
            }
            _ => {
                self.utf8_buf.push(b);
                self.try_emit_utf8(out);
            }
        }
    }

    fn try_emit_utf8(&mut self, out: &mut Vec<Key>) {
        match std::str::from_utf8(&self.utf8_buf) {
            Ok(s) => {
                for ch in s.chars() {
                    out.push(Key::Char(ch));
                }
                self.utf8_buf.clear();
            }
            Err(err) => {
                if err.error_len().is_some() {
                    self.utf8_buf.clear();
                }
            }
        }
    }

    fn flush_utf8(&mut self, out: &mut Vec<Key>) {
        if self.utf8_buf.is_empty() {
            return;
        }
        self.try_emit_utf8(out);
        self.utf8_buf.clear();
    }
}

fn parse_csi(bytes: &[u8]) -> Option<Key> {
    match bytes {
        [b'A'] => Some(Key::Up),
        [b'B'] => Some(Key::Down),
        [b'C'] => Some(Key::Right),
        [b'D'] => Some(Key::Left),
        [b'5', b'~'] => Some(Key::PageUp),
        [b'6', b'~'] => Some(Key::PageDown),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::ByteDecoder;
    use crate::keys::Key;

    #[test]
    fn decode_arrow_sequence() {
        let mut d = ByteDecoder::new();
        assert_eq!(d.feed_bytes(&[0x1b, b'[', b'A']), vec![Key::Up]);
    }

    #[test]
    fn decode_esc_with_timeout_flush() {
        let mut d = ByteDecoder::new();
        assert!(d.feed_bytes(&[0x1b]).is_empty());
        assert_eq!(d.flush_pending(), vec![Key::Esc]);
    }

    #[test]
    fn decode_ctrl_caret() {
        let mut d = ByteDecoder::new();
        assert_eq!(d.feed_bytes(&[0x1e]), vec![Key::Ctrl('^')]);
    }
}
