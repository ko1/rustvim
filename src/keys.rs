#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Ctrl(char),
    Esc,
    Enter,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Tab,
}

pub fn parse_key_stream(input: &str) -> Vec<Key> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let rest = &input[i..];
        if rest.starts_with('<') {
            if let Some(end) = rest.find('>') {
                let token = &rest[1..end];
                if let Some(key) = parse_angle_token(token) {
                    out.push(key);
                    i += end + 1;
                    continue;
                }
            }
        }

        let ch = rest.chars().next().expect("slice non-empty");
        out.push(Key::Char(ch));
        i += ch.len_utf8();
    }
    out
}

fn parse_angle_token(token: &str) -> Option<Key> {
    if let Some(ctrl) = token.strip_prefix("C-").or_else(|| token.strip_prefix("c-")) {
        if ctrl.chars().count() == 1 {
            return ctrl.chars().next().map(|ch| Key::Ctrl(ch.to_ascii_lowercase()));
        }
    }
    match token.to_ascii_lowercase().as_str() {
        "esc" => Some(Key::Esc),
        "cr" | "enter" | "return" => Some(Key::Enter),
        "bs" | "backspace" => Some(Key::Backspace),
        "tab" => Some(Key::Tab),
        "lt" => Some(Key::Char('<')),
        "left" => Some(Key::Left),
        "right" => Some(Key::Right),
        "up" => Some(Key::Up),
        "down" => Some(Key::Down),
        "pageup" => Some(Key::PageUp),
        "pagedown" => Some(Key::PageDown),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_key_stream, Key};

    #[test]
    fn parse_mixed_stream() {
        assert_eq!(
            parse_key_stream("iabc<Esc>:w<CR><C-r>"),
            vec![
                Key::Char('i'),
                Key::Char('a'),
                Key::Char('b'),
                Key::Char('c'),
                Key::Esc,
                Key::Char(':'),
                Key::Char('w'),
                Key::Enter,
                Key::Ctrl('r'),
            ]
        );
    }

    #[test]
    fn parse_lt_token() {
        assert_eq!(parse_key_stream("a<lt>b"), vec![Key::Char('a'), Key::Char('<'), Key::Char('b')]);
    }
}
