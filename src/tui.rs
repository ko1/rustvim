use std::io::{self, Read, Write};

use crate::editor::{CommandLineKind, Editor, Mode, VisualKind, WindowLayout};
use crate::terminal::{ByteDecoder, RawTerminal};
use crate::window::Window;

pub fn run(editor: &mut Editor) -> io::Result<()> {
    let mut term = RawTerminal::enter()?;
    term.enable_alt_screen();
    let mut stdout = io::stdout();
    let mut stdin = io::stdin();
    let mut decoder = ByteDecoder::new();

    loop {
        let (rows, cols) = term.size();
        let rows = rows.max(3);
        let cols = cols.max(1);
        let top_rows = usize::from(editor.tab_count() > 1);
        let text_rows = rows.saturating_sub(2 + top_rows).max(1);
        let pane_layout = compute_pane_layout(
            editor.window_count().max(1),
            editor.window_layout(),
            text_rows,
            cols,
        );
        let cur_idx = editor
            .current_window_index_for_render()
            .min(pane_layout.rects.len().saturating_sub(1));
        let cur_rect = pane_layout
            .rects
            .get(cur_idx)
            .cloned()
            .unwrap_or(Rect { x: 0, y: 0, w: cols, h: text_rows.max(1) });
        let cur_text_w = if let Some(buf) = editor.buffer_by_id(editor.current_window.buffer_id) {
            pane_text_width(editor.current_window.number, editor.current_window.relativenumber, buf, cur_rect.w)
        } else {
            cur_rect.w.max(1)
        };
        editor.ensure_visible(cur_rect.h.max(1), cur_text_w.max(1));
        render(editor, rows, cols, &mut stdout)?;
        stdout.flush()?;

        if editor.should_quit() {
            break;
        }

        let mut buf = [0u8; 64];
        let n = stdin.read(&mut buf)?;
        let keys = if n == 0 {
            decoder.flush_pending()
        } else {
            decoder.feed_bytes(&buf[..n])
        };
        if !keys.is_empty() {
            editor.feed_keys(&keys);
        }
    }

    Ok(())
}

fn render(editor: &Editor, rows: usize, cols: usize, out: &mut impl Write) -> io::Result<()> {
    let rows = rows.max(3);
    let cols = cols.max(1);
    let top_rows = usize::from(editor.tab_count() > 1);
    let text_rows = rows.saturating_sub(2 + top_rows).max(1);
    let buf = editor.current_buffer();
    let win = &editor.current_window;
    let windows = editor.windows_snapshot_for_render();
    let layout = compute_pane_layout(
        windows.len().max(1),
        editor.window_layout(),
        text_rows,
        cols,
    );

    let mut screen = String::new();
    screen.push_str("\x1b[2J\x1b[H");

    if top_rows == 1 {
        let tabline = render_tabline(editor, cols);
        screen.push_str(&tabline);
        screen.push_str("\x1b[K\r\n");
    }

    let mut grid = vec![vec![' '; cols]; text_rows];
    draw_panes(&mut grid, editor, &windows, &layout);
    draw_separators(&mut grid, &layout);

    for (i, row) in grid.iter().enumerate() {
        let line: String = row.iter().collect();
        screen.push_str(&line);
        screen.push_str("\x1b[K");
        if i + 1 < rows {
            screen.push_str("\r\n");
        }
    }

    let mode_name = match &editor.mode {
        Mode::Normal => "NORMAL",
        Mode::Insert => "INSERT",
        Mode::Visual(state) => match state.kind {
            VisualKind::Char => "VISUAL",
            VisualKind::Line => "V-LINE",
        },
        Mode::CommandLine(state) => match state.kind {
            CommandLineKind::Ex => "CMD",
            CommandLineKind::SearchForward => "SEARCH/",
            CommandLineKind::SearchBackward => "SEARCH?",
        },
    };
    let status_left = format!(
        " {} {}{} ",
        mode_name,
        buf.display_name(),
        if buf.modified { " [+]" } else { "" }
    );
    let pos_right = format!(
        " t{}/{} w{}/{} {}:{} ",
        editor.current_tab_number(),
        editor.tab_count(),
        editor.current_window_number(),
        editor.window_count(),
        win.cursor_y + 1,
        win.cursor_x + 1
    );
    let status_line = pad_status_line(&status_left, &pos_right, cols);
    screen.push_str("\x1b[7m");
    screen.push_str(&status_line);
    screen.push_str("\x1b[m\x1b[K\r\n");

    let msg = truncate_chars(editor.status(), cols);
    screen.push_str(&msg);
    screen.push_str("\x1b[K");

    let (cursor_row, cursor_col) = cursor_position(editor, top_rows, text_rows, cols, &layout);
    screen.push_str(&format!("\x1b[{};{}H", cursor_row + 1, cursor_col + 1));

    out.write_all(screen.as_bytes())
}

fn cursor_position(
    editor: &Editor,
    top_rows: usize,
    text_rows: usize,
    cols: usize,
    layout: &PaneLayout,
) -> (usize, usize) {
    match &editor.mode {
        Mode::CommandLine(state) => {
            let prefix = 1usize;
            let col = (prefix + state.cursor).min(cols.saturating_sub(1));
            (top_rows + text_rows + 1, col)
        }
        _ => {
            let idx = editor
                .current_window_index_for_render()
                .min(layout.rects.len().saturating_sub(1));
            let rect = layout.rects.get(idx).cloned().unwrap_or(Rect {
                x: 0,
                y: 0,
                w: cols.max(1),
                h: text_rows.max(1),
            });
            let prefix_w = editor
                .buffer_by_id(editor.current_window.buffer_id)
                .map(|buf| line_number_col_width(editor.current_window.number, editor.current_window.relativenumber, buf))
                .unwrap_or(0)
                .min(rect.w);
            let text_w = rect.w.saturating_sub(prefix_w).max(1);
            let (y, x) = if editor.current_window.wrap {
                let visual_row = editor.wrapped_visual_row_for_window_cursor(&editor.current_window, text_w);
                let local_y = visual_row
                    .saturating_sub(editor.current_window.row_offset)
                    .min(rect.h.saturating_sub(1));
                let local_x = editor.current_window.cursor_x % text_w;
                (
                    rect.y + local_y,
                    rect.x + prefix_w + local_x.min(text_w.saturating_sub(1)),
                )
            } else {
                let y = rect.y
                    + editor
                        .current_window
                        .cursor_y
                        .saturating_sub(editor.current_window.row_offset)
                        .min(rect.h.saturating_sub(1));
                let x = rect.x
                    + prefix_w
                    + editor
                        .current_window
                        .cursor_x
                        .saturating_sub(editor.current_window.col_offset)
                        .min(text_w.saturating_sub(1));
                (y, x)
            };
            (top_rows + y, x)
        }
    }
}

fn draw_panes(grid: &mut [Vec<char>], editor: &Editor, windows: &[Window], layout: &PaneLayout) {
    for (win, rect) in windows.iter().zip(layout.rects.iter()) {
        let Some(buf) = editor.buffer_by_id(win.buffer_id) else {
            continue;
        };
        let prefix_w = line_number_col_width(win.number, win.relativenumber, buf).min(rect.w);
        let text_w = rect.w.saturating_sub(prefix_w).max(1);
        for row in 0..rect.h {
            let gy = rect.y + row;
            if gy >= grid.len() {
                continue;
            }
            let pane_row = if win.wrap {
                wrapped_pane_row(buf, win, text_w, row)
            } else {
                plain_pane_row(buf, win, text_w, row)
            };
            if prefix_w > 0 {
                let prefix = match pane_row.buf_y {
                    Some(buf_y) => format_line_number(
                        win.number,
                        win.relativenumber,
                        buf.line_count(),
                        buf_y,
                        win.cursor_y,
                        prefix_w,
                    ),
                    None => " ".repeat(prefix_w),
                };
                write_str_at(grid, gy, rect.x, prefix_w, &prefix);
            }
            write_str_at(grid, gy, rect.x + prefix_w, text_w, &pane_row.text);
        }
    }
}

fn draw_separators(grid: &mut [Vec<char>], layout: &PaneLayout) {
    for &y in &layout.h_separators {
        if let Some(row) = grid.get_mut(y) {
            for ch in row.iter_mut() {
                *ch = '-';
            }
        }
    }
    for &x in &layout.v_separators {
        for row in grid.iter_mut() {
            if x < row.len() {
                row[x] = '|';
            }
        }
    }
    for &y in &layout.h_separators {
        if let Some(row) = grid.get_mut(y) {
            for &x in &layout.v_separators {
                if x < row.len() {
                    row[x] = '+';
                }
            }
        }
    }
}

fn write_str_at(grid: &mut [Vec<char>], y: usize, x: usize, max_w: usize, s: &str) {
    let Some(row) = grid.get_mut(y) else {
        return;
    };
    for (i, ch) in s.chars().take(max_w).enumerate() {
        let gx = x + i;
        if gx >= row.len() {
            break;
        }
        row[gx] = ch;
    }
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

#[derive(Debug, Clone)]
struct PaneLayout {
    rects: Vec<Rect>,
    h_separators: Vec<usize>,
    v_separators: Vec<usize>,
}

fn compute_pane_layout(count: usize, layout: WindowLayout, h: usize, w: usize) -> PaneLayout {
    let count = count.max(1);
    match layout {
        WindowLayout::Single => PaneLayout {
            rects: vec![Rect { x: 0, y: 0, w, h }],
            h_separators: vec![],
            v_separators: vec![],
        },
        WindowLayout::Horizontal => split_rects(count, h, w, true),
        WindowLayout::Vertical => split_rects(count, h, w, false),
    }
}

fn split_rects(count: usize, h: usize, w: usize, horizontal: bool) -> PaneLayout {
    if count <= 1 {
        return PaneLayout {
            rects: vec![Rect { x: 0, y: 0, w, h }],
            h_separators: vec![],
            v_separators: vec![],
        };
    }

    let total = if horizontal { h } else { w };
    let want_sep = total >= count * 2 - 1;
    let sep_count = if want_sep { count - 1 } else { 0 };
    let content_total = total.saturating_sub(sep_count);
    let sizes = split_sizes(content_total, count);
    let mut rects = Vec::with_capacity(count);
    let mut h_seps = Vec::new();
    let mut v_seps = Vec::new();
    let mut pos = 0;
    for (i, size) in sizes.into_iter().enumerate() {
        if horizontal {
            rects.push(Rect { x: 0, y: pos, w, h: size });
        } else {
            rects.push(Rect { x: pos, y: 0, w: size, h });
        }
        pos += size;
        if want_sep && i + 1 < count {
            if horizontal {
                h_seps.push(pos);
            } else {
                v_seps.push(pos);
            }
            pos += 1;
        }
    }
    PaneLayout { rects, h_separators: h_seps, v_separators: v_seps }
}

fn split_sizes(total: usize, n: usize) -> Vec<usize> {
    if n == 0 {
        return vec![];
    }
    let base = total / n;
    let rem = total % n;
    (0..n).map(|i| base + usize::from(i < rem)).collect()
}

fn clip_chars(s: &str, offset: usize, width: usize) -> String {
    s.chars().skip(offset).take(width).collect()
}

fn wrapped_pane_row(buf: &crate::buffer::Buffer, win: &Window, width: usize, pane_row: usize) -> PaneRow {
    let width = width.max(1);
    let target_visual = win.row_offset + pane_row;
    let mut visual = 0usize;
    for y in 0..buf.line_count() {
        let line = buf.line(y).unwrap_or("");
        let chars: Vec<char> = line.chars().collect();
        let segs = chars.len().max(1).div_ceil(width);
        if target_visual < visual + segs {
            let seg_idx = target_visual - visual;
            if chars.is_empty() {
                return PaneRow { buf_y: Some(y), text: String::new() };
            }
            let start = seg_idx * width;
            return PaneRow {
                buf_y: Some(y),
                text: chars.into_iter().skip(start).take(width).collect(),
            };
        }
        visual += segs;
    }
    PaneRow { buf_y: None, text: "~".to_string() }
}

fn plain_pane_row(buf: &crate::buffer::Buffer, win: &Window, width: usize, pane_row: usize) -> PaneRow {
    let y = win.row_offset + pane_row;
    if let Some(line) = buf.line(y) {
        PaneRow {
            buf_y: Some(y),
            text: clip_chars(line, win.col_offset, width),
        }
    } else {
        PaneRow { buf_y: None, text: "~".to_string() }
    }
}

fn line_number_col_width(number: bool, relativenumber: bool, buf: &crate::buffer::Buffer) -> usize {
    if !number && !relativenumber {
        return 0;
    }
    let digits = buf.line_count().max(1).to_string().len();
    digits + 1
}

fn pane_text_width(number: bool, relativenumber: bool, buf: &crate::buffer::Buffer, pane_w: usize) -> usize {
    let prefix = line_number_col_width(number, relativenumber, buf).min(pane_w);
    pane_w.saturating_sub(prefix).max(1)
}

fn format_line_number(
    number: bool,
    relativenumber: bool,
    line_count: usize,
    buf_y: usize,
    cursor_y: usize,
    width: usize,
) -> String {
    if width == 0 {
        return String::new();
    }
    if !number && !relativenumber {
        return " ".repeat(width);
    }
    let line_no = buf_y + 1;
    let value = if relativenumber {
        let rel = buf_y.abs_diff(cursor_y);
        if rel == 0 {
            if number { line_no } else { 0 }
        } else {
            rel
        }
    } else {
        line_no
    };
    let digits = line_count.max(1).to_string().len();
    let num = format!("{value:>digits$}");
    let mut s = format!("{num} ");
    if s.chars().count() > width {
        s = truncate_chars(&s, width);
    } else if s.chars().count() < width {
        s = format!("{}{}", " ".repeat(width - s.chars().count()), s);
    }
    s
}

fn truncate_chars(s: &str, width: usize) -> String {
    s.chars().take(width).collect()
}

fn pad_status_line(left: &str, right: &str, width: usize) -> String {
    let left_len = left.chars().count();
    let right_len = right.chars().count();
    if left_len + right_len >= width {
        return truncate_chars(left, width);
    }
    let spaces = width - left_len - right_len;
    format!("{left}{}{right}", " ".repeat(spaces))
}

fn render_tabline(editor: &Editor, width: usize) -> String {
    let labels = editor.tab_labels_for_render();
    let mut out = String::new();
    for (i, label) in labels.iter().enumerate() {
        if i == editor.current_tab_number() - 1 {
            out.push('[');
            out.push_str(label);
            out.push(']');
        } else {
            out.push(' ');
            out.push_str(label);
            out.push(' ');
        }
        if i + 1 < labels.len() {
            out.push('|');
        }
    }
    truncate_chars(&out, width)
}

#[derive(Debug, Clone)]
struct PaneRow {
    buf_y: Option<usize>,
    text: String,
}

#[cfg(test)]
mod tests {
    use super::{compute_pane_layout, format_line_number, line_number_col_width, split_sizes};
    use crate::buffer::Buffer;
    use crate::editor::WindowLayout;

    #[test]
    fn split_sizes_balanced() {
        assert_eq!(split_sizes(10, 3), vec![4, 3, 3]);
        assert_eq!(split_sizes(2, 3), vec![1, 1, 0]);
    }

    #[test]
    fn horizontal_layout_uses_separators_when_room() {
        let l = compute_pane_layout(3, WindowLayout::Horizontal, 10, 20);
        assert_eq!(l.rects.len(), 3);
        assert_eq!(l.h_separators.len(), 2);
    }

    #[test]
    fn vertical_layout_basic() {
        let l = compute_pane_layout(2, WindowLayout::Vertical, 8, 20);
        assert_eq!(l.rects.len(), 2);
        assert_eq!(l.v_separators.len(), 1);
    }

    #[test]
    fn line_number_helpers() {
        let b = Buffer::from_text("a\nb\nc\n");
        assert_eq!(line_number_col_width(true, false, &b), 2);
        assert_eq!(format_line_number(true, false, b.line_count(), 1, 1, 2), "2 ");
        assert_eq!(format_line_number(true, true, b.line_count(), 2, 1, 2), "1 ");
    }
}
