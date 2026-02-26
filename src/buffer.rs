use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Buffer {
    pub lines: Vec<String>,
    pub path: Option<PathBuf>,
    pub modified: bool,
    pub readonly: bool,
    pub modifiable: bool,
    pub tabstop: usize,
    pub filetype: String,
}

impl Buffer {
    pub fn new_empty() -> Self {
        Self {
            lines: vec![String::new()],
            path: None,
            modified: false,
            readonly: false,
            modifiable: true,
            tabstop: 4,
            filetype: String::new(),
        }
    }

    pub fn from_text(text: &str) -> Self {
        let mut lines: Vec<String> = text.split('\n').map(ToString::to_string).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        Self {
            lines,
            path: None,
            modified: false,
            readonly: false,
            modifiable: true,
            tabstop: 4,
            filetype: String::new(),
        }
    }

    pub fn scratch(name: impl AsRef<str>, text: &str) -> Self {
        let mut buf = Self::from_text(text);
        buf.path = Some(PathBuf::from(name.as_ref()));
        buf.readonly = true;
        buf.modifiable = false;
        buf.modified = false;
        buf
    }

    pub fn open_or_new(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        match fs::read_to_string(path) {
            Ok(text) => {
                let mut buf = Self::from_text(&text);
                buf.path = Some(path.to_path_buf());
                buf.filetype = detect_filetype(path);
                Ok(buf)
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let mut buf = Self::new_empty();
                buf.path = Some(path.to_path_buf());
                buf.filetype = detect_filetype(path);
                Ok(buf)
            }
            Err(err) => Err(err),
        }
    }

    pub fn reload(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        let text = fs::read_to_string(path)?;
        self.lines = text.split('\n').map(ToString::to_string).collect();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.modified = false;
        Ok(())
    }

    pub fn write(&mut self, path: Option<PathBuf>) -> io::Result<PathBuf> {
        if self.readonly || !self.modifiable {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "buffer is readonly/modifiable=false",
            ));
        }
        if let Some(path) = path {
            self.path = Some(path);
        }
        let target = self
            .path
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file path"))?;

        fs::write(&target, self.lines.join("\n"))?;
        self.modified = false;
        Ok(target)
    }

    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "[No Name]".to_string())
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn line(&self, y: usize) -> Option<&str> {
        self.lines.get(y).map(String::as_str)
    }

    pub fn line_len_chars(&self, y: usize) -> usize {
        self.line(y).map(char_len).unwrap_or(0)
    }

    pub fn first_nonblank_x(&self, y: usize) -> usize {
        self.line(y)
            .map(|line| {
                line.chars()
                    .position(|c| !c.is_whitespace())
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    }

    pub fn insert_char(&mut self, y: usize, x: usize, ch: char) -> bool {
        if !self.modifiable || self.readonly {
            return false;
        }
        let Some(line) = self.lines.get_mut(y) else {
            return false;
        };
        let byte = char_to_byte_idx(line, x);
        line.insert(byte, ch);
        self.modified = true;
        true
    }

    pub fn insert_str(&mut self, y: usize, x: usize, s: &str) -> bool {
        if !self.modifiable || self.readonly {
            return false;
        }
        let Some(line) = self.lines.get_mut(y) else {
            return false;
        };
        let byte = char_to_byte_idx(line, x);
        line.insert_str(byte, s);
        self.modified = true;
        true
    }

    pub fn insert_newline(&mut self, y: usize, x: usize) -> Option<(usize, usize)> {
        if !self.modifiable || self.readonly {
            return None;
        }
        let line = self.lines.get(y)?.clone();
        let split = char_to_byte_idx(&line, x);
        let left = line[..split].to_string();
        let right = line[split..].to_string();
        self.lines[y] = left;
        self.lines.insert(y + 1, right);
        self.modified = true;
        Some((y + 1, 0))
    }

    pub fn backspace(&mut self, y: usize, x: usize) -> Option<(usize, usize)> {
        if !self.modifiable || self.readonly {
            return None;
        }
        if y >= self.lines.len() {
            return None;
        }
        if x > 0 {
            let line = self.lines.get_mut(y)?;
            let start = char_to_byte_idx(line, x - 1);
            let end = char_to_byte_idx(line, x);
            line.replace_range(start..end, "");
            self.modified = true;
            return Some((y, x - 1));
        }
        if y == 0 {
            return Some((0, 0));
        }

        let current = self.lines.remove(y);
        let prev = self.lines.get_mut(y - 1)?;
        let prev_len = char_len(prev);
        prev.push_str(&current);
        self.modified = true;
        Some((y - 1, prev_len))
    }

    pub fn delete_char(&mut self, y: usize, x: usize) -> bool {
        if !self.modifiable || self.readonly {
            return false;
        }
        let Some(line) = self.lines.get_mut(y) else {
            return false;
        };
        if x >= char_len(line) {
            return false;
        }
        let start = char_to_byte_idx(line, x);
        let end = char_to_byte_idx(line, x + 1);
        line.replace_range(start..end, "");
        self.modified = true;
        true
    }

    pub fn replace_char(&mut self, y: usize, x: usize, ch: char) -> bool {
        if !self.modifiable || self.readonly {
            return false;
        }
        let Some(line) = self.lines.get_mut(y) else {
            return false;
        };
        if x >= char_len(line) {
            return false;
        }
        let start = char_to_byte_idx(line, x);
        let end = char_to_byte_idx(line, x + 1);
        line.replace_range(start..end, &ch.to_string());
        self.modified = true;
        true
    }

    pub fn delete_to_eol(&mut self, y: usize, x: usize) -> bool {
        if !self.modifiable || self.readonly {
            return false;
        }
        let Some(line) = self.lines.get_mut(y) else {
            return false;
        };
        let start = char_to_byte_idx(line, x);
        if start >= line.len() {
            return false;
        }
        line.truncate(start);
        self.modified = true;
        true
    }

    pub fn insert_line(&mut self, y: usize, text: String) -> bool {
        if !self.modifiable || self.readonly {
            return false;
        }
        let idx = y.min(self.lines.len());
        self.lines.insert(idx, text);
        self.modified = true;
        true
    }

    pub fn delete_line(&mut self, y: usize) -> Option<String> {
        if !self.modifiable || self.readonly {
            return None;
        }
        if y >= self.lines.len() {
            return None;
        }
        let removed = self.lines.remove(y);
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.modified = true;
        Some(removed)
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    if char_idx == 0 {
        return 0;
    }
    s.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or(s.len())
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn detect_filetype(path: &Path) -> String {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    match ext {
        "rs" => "rust",
        "rb" => "ruby",
        "json" => "json",
        "md" => "markdown",
        "toml" => "toml",
        "txt" => "text",
        _ => "",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::Buffer;

    #[test]
    fn insert_and_split_line() {
        let mut b = Buffer::from_text("abc");
        assert!(b.insert_char(0, 1, 'X'));
        assert_eq!(b.line(0), Some("aXbc"));
        let pos = b.insert_newline(0, 2);
        assert_eq!(pos, Some((1, 0)));
        assert_eq!(b.line(0), Some("aX"));
        assert_eq!(b.line(1), Some("bc"));
    }

    #[test]
    fn backspace_joins_lines() {
        let mut b = Buffer::from_text("ab\ncd");
        let pos = b.backspace(1, 0);
        assert_eq!(pos, Some((0, 2)));
        assert_eq!(b.line_count(), 1);
        assert_eq!(b.line(0), Some("abcd"));
    }
}
