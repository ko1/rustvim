use std::io;
use std::path::PathBuf;
use std::collections::HashMap;

use crate::buffer::Buffer;
use crate::ex;
use crate::keys::Key;
use crate::window::Window;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Insert,
    Visual(VisualState),
    CommandLine(CommandLineState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLineState {
    pub kind: CommandLineKind,
    pub input: String,
    pub cursor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandLineKind {
    Ex,
    SearchForward,
    SearchBackward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualState {
    pub kind: VisualKind,
    pub anchor_x: usize,
    pub anchor_y: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualKind {
    Char,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowLayout {
    Single,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingNormal {
    None,
    RegisterPrefix,
    MacroRecordReg,
    MacroPlayReg,
    G,
    D,
    DTextObjInner,
    DTextObjAround,
    Y,
    YTextObjInner,
    YTextObjAround,
    C,
    CTextObjInner,
    CTextObjAround,
    CtrlW,
    Z,
    BigZ,
    FindCharForward,
    FindCharBackward,
    TillCharForward,
    TillCharBackward,
    ReplaceChar,
    MarkSet,
    MarkJumpLine,
    MarkJumpExact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirectionMotion {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScreenLineTarget {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FindDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FindState {
    target: char,
    direction: FindDirection,
    till: bool,
}

#[derive(Debug, Clone)]
struct UndoState {
    lines: Vec<String>,
    cursor_x: usize,
    cursor_y: usize,
}

#[derive(Debug, Clone, Default)]
struct YankBuffer {
    text: String,
    linewise: bool,
}

#[derive(Debug, Clone)]
struct SearchState {
    pattern: String,
    direction: SearchDirection,
}

#[derive(Debug, Clone)]
pub struct QuickfixEntry {
    pub buffer_id: usize,
    pub line: usize,
    pub col: usize,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct JumpPos {
    buffer_id: usize,
    line: usize,
    col: usize,
}

#[derive(Debug, Clone)]
struct TabPage {
    windows: Vec<Window>,
    current_window_index: usize,
    layout: WindowLayout,
}

const SCRATCH_QUICKFIX: &str = "[Quickfix List]";
const SCRATCH_LOCATION: &str = "[Location List]";
const SCRATCH_TABS: &str = "[Tabs]";
const SCRATCH_BUFFERS: &str = "[Buffers]";

pub struct Editor {
    pub buffers: Vec<Buffer>,
    pub current_window: Window,
    pub mode: Mode,
    status: String,
    should_quit: bool,
    pending_normal: PendingNormal,
    pending_count: Option<usize>,
    last_change_keys: Option<Vec<Key>>,
    pending_visual_textobj_around: Option<bool>,
    pending_register: Option<char>,
    named_macros: HashMap<char, Vec<Key>>,
    recording_macro_reg: Option<char>,
    recording_macro_append: bool,
    recording_macro_buf: Vec<Key>,
    last_played_macro_reg: Option<char>,
    macro_replay_depth: usize,
    suppress_macro_recording: bool,
    last_view_rows: usize,
    undo_stack: Vec<UndoState>,
    redo_stack: Vec<UndoState>,
    yank: YankBuffer,
    named_registers: HashMap<char, YankBuffer>,
    numbered_registers: Vec<YankBuffer>,
    yank_register_0: YankBuffer,
    last_search: Option<SearchState>,
    last_find: Option<FindState>,
    ex_history: Vec<String>,
    search_history: Vec<String>,
    user_ex_commands: HashMap<String, String>,
    ex_command_expansion_depth: usize,
    quickfix_list: Vec<QuickfixEntry>,
    quickfix_index: Option<usize>,
    quickfix_open: bool,
    location_list: Vec<QuickfixEntry>,
    location_index: Option<usize>,
    location_open: bool,
    marks: HashMap<char, JumpPos>,
    jumplist: Vec<JumpPos>,
    jumplist_index: Option<usize>,
    windows: Vec<Window>,
    current_window_index: usize,
    window_layout: WindowLayout,
    tabs: Vec<TabPage>,
    current_tab_index: usize,
    alternate_buffer_id: Option<usize>,
    ignorecase: bool,
    smartcase: bool,
    hlsearch: bool,
}

impl Editor {
    pub fn new() -> Self {
        Self::from_buffer(Buffer::new_empty())
    }

    pub fn open_or_new(path: PathBuf) -> io::Result<Self> {
        Ok(Self::from_buffer(Buffer::open_or_new(path)?))
    }

    pub fn from_buffer(buffer: Buffer) -> Self {
        let current_window = Window::new(0);
        let windows = vec![current_window.clone()];
        let window_layout = WindowLayout::Single;
        let tabs = vec![TabPage {
            windows: windows.clone(),
            current_window_index: 0,
            layout: window_layout,
        }];
        Self {
            buffers: vec![buffer],
            current_window,
            mode: Mode::Normal,
            status: String::from("ready"),
            should_quit: false,
            pending_normal: PendingNormal::None,
            pending_count: None,
            last_change_keys: None,
            pending_visual_textobj_around: None,
            pending_register: None,
            named_macros: HashMap::new(),
            recording_macro_reg: None,
            recording_macro_append: false,
            recording_macro_buf: Vec::new(),
            last_played_macro_reg: None,
            macro_replay_depth: 0,
            suppress_macro_recording: false,
            last_view_rows: 12,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            yank: YankBuffer::default(),
            named_registers: HashMap::new(),
            numbered_registers: vec![YankBuffer::default(); 9],
            yank_register_0: YankBuffer::default(),
            last_search: None,
            last_find: None,
            ex_history: Vec::new(),
            search_history: Vec::new(),
            user_ex_commands: HashMap::new(),
            ex_command_expansion_depth: 0,
            quickfix_list: Vec::new(),
            quickfix_index: None,
            quickfix_open: false,
            location_list: Vec::new(),
            location_index: None,
            location_open: false,
            marks: HashMap::new(),
            jumplist: Vec::new(),
            jumplist_index: None,
            windows,
            current_window_index: 0,
            window_layout,
            tabs,
            current_tab_index: 0,
            alternate_buffer_id: None,
            ignorecase: false,
            smartcase: false,
            hlsearch: false,
        }
    }

    pub fn current_buffer(&self) -> &Buffer {
        let id = self.current_window.buffer_id;
        &self.buffers[id]
    }

    pub fn current_buffer_mut(&mut self) -> &mut Buffer {
        let id = self.current_window.buffer_id;
        &mut self.buffers[id]
    }

    pub fn current_buffer_index(&self) -> usize {
        self.current_window.buffer_id
    }

    pub fn alternate_buffer_index(&self) -> Option<usize> {
        self.alternate_buffer_id
    }

    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn current_tab_number(&self) -> usize {
        self.current_tab_index + 1
    }

    pub fn current_window_number(&self) -> usize {
        self.current_window_index + 1
    }

    pub fn window_layout(&self) -> WindowLayout {
        self.window_layout
    }

    pub fn windows_snapshot_for_render(&self) -> Vec<Window> {
        let mut windows = self.windows.clone();
        if self.current_window_index < windows.len() {
            windows[self.current_window_index] = self.current_window.clone();
        } else {
            windows.push(self.current_window.clone());
        }
        windows
    }

    pub fn current_window_index_for_render(&self) -> usize {
        self.current_window_index
    }

    pub fn buffer_by_id(&self, id: usize) -> Option<&Buffer> {
        self.buffers.get(id)
    }

    pub fn current_wrap(&self) -> bool {
        self.current_window.wrap
    }

    pub fn current_number(&self) -> bool {
        self.current_window.number
    }

    pub fn current_relativenumber(&self) -> bool {
        self.current_window.relativenumber
    }

    pub fn current_tabstop(&self) -> usize {
        self.current_buffer().tabstop.max(1)
    }

    pub fn current_filetype(&self) -> &str {
        &self.current_buffer().filetype
    }

    pub fn ignorecase(&self) -> bool {
        self.ignorecase
    }

    pub fn smartcase(&self) -> bool {
        self.smartcase
    }

    pub fn hlsearch(&self) -> bool {
        self.hlsearch
    }

    pub fn set_current_wrap(&mut self, wrap: bool) {
        self.current_window.wrap = wrap;
        if wrap {
            self.current_window.col_offset = 0;
        }
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
    }

    pub fn set_current_number(&mut self, number: bool) {
        self.current_window.number = number;
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
    }

    pub fn set_current_relativenumber(&mut self, relativenumber: bool) {
        self.current_window.relativenumber = relativenumber;
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
    }

    pub fn set_ignorecase(&mut self, v: bool) {
        self.ignorecase = v;
    }

    pub fn set_smartcase(&mut self, v: bool) {
        self.smartcase = v;
    }

    pub fn set_hlsearch(&mut self, v: bool) {
        self.hlsearch = v;
    }

    pub fn set_current_tabstop(&mut self, v: usize) {
        self.current_buffer_mut().tabstop = v.max(1);
    }

    pub fn set_current_filetype(&mut self, v: impl Into<String>) {
        self.current_buffer_mut().filetype = v.into();
    }

    pub fn tab_labels_for_render(&self) -> Vec<String> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let widx = tab.current_window_index.min(tab.windows.len().saturating_sub(1));
                let name = tab
                    .windows
                    .get(widx)
                    .and_then(|w| self.buffers.get(w.buffer_id))
                    .map(|b| b.display_name())
                    .unwrap_or_else(|| "[No Name]".to_string());
                format!("{}:{}", i + 1, name)
            })
            .collect()
    }

    pub fn replace_current_buffer(&mut self, buffer: Buffer) {
        let id = self.current_window.buffer_id;
        self.buffers[id] = buffer;
        self.current_window.cursor_x = 0;
        self.current_window.cursor_y = 0;
        self.mode = Mode::Normal;
        self.pending_normal = PendingNormal::None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
    }

    pub fn list_buffers_summary(&self) -> String {
        let current = self.current_buffer_index();
        self.buffers
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let cur = if i == current { '%' } else { ' ' };
                let alt = if Some(i) == self.alternate_buffer_id { '#' } else { ' ' };
                let modf = if b.modified { '+' } else { ' ' };
                format!("{:>3}{cur}{alt}{modf} {}", i + 1, b.display_name())
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }

    pub fn buffers_lines(&self) -> Vec<String> {
        let current = self.current_buffer_index();
        let mut out = vec![format!("buffers {}", self.buffers.len())];
        for (i, b) in self.buffers.iter().enumerate() {
            let cur = if i == current { '%' } else { ' ' };
            let alt = if Some(i) == self.alternate_buffer_id { '#' } else { ' ' };
            let modf = if b.modified { '+' } else { ' ' };
            out.push(format!("{:>3}{cur}{alt}{modf} {}", i + 1, b.display_name()));
        }
        out
    }

    fn set_current_buffer_id(&mut self, next: usize) {
        if next >= self.buffers.len() {
            return;
        }
        let cur = self.current_window.buffer_id;
        if cur != next {
            self.alternate_buffer_id = Some(cur);
            self.current_window.buffer_id = next;
        }
    }

    pub fn switch_to_alternate_buffer(&mut self) -> bool {
        let Some(alt) = self.alternate_buffer_id else {
            return false;
        };
        if alt >= self.buffers.len() {
            return false;
        }
        self.set_current_buffer_id(alt);
        self.current_window.cursor_x = 0;
        self.current_window.cursor_y = 0;
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        true
    }

    pub fn delete_alternate_buffer(&mut self) -> bool {
        let Some(alt) = self.alternate_buffer_id else {
            return false;
        };
        self.delete_buffer_by_index(alt)
    }

    pub fn buffer_next(&mut self) -> bool {
        if self.buffers.is_empty() {
            return false;
        }
        let next = (self.current_window.buffer_id + 1) % self.buffers.len();
        self.set_current_buffer_id(next);
        self.current_window.cursor_x = 0;
        self.current_window.cursor_y = 0;
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        true
    }

    pub fn buffer_prev(&mut self) -> bool {
        if self.buffers.is_empty() {
            return false;
        }
        let cur = self.current_window.buffer_id;
        let prev = if cur == 0 { self.buffers.len() - 1 } else { cur - 1 };
        self.set_current_buffer_id(prev);
        self.current_window.cursor_x = 0;
        self.current_window.cursor_y = 0;
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        true
    }

    pub fn switch_buffer_by_index_1based(&mut self, idx1: usize) -> bool {
        if idx1 == 0 || idx1 > self.buffers.len() {
            return false;
        }
        self.set_current_buffer_id(idx1 - 1);
        self.current_window.cursor_x = 0;
        self.current_window.cursor_y = 0;
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        true
    }

    pub fn switch_buffer_by_name(&mut self, name: &str) -> bool {
        if let Some((idx, _)) = self
            .buffers
            .iter()
            .enumerate()
            .find(|(_, b)| b.display_name() == name)
        {
            self.set_current_buffer_id(idx);
            self.current_window.cursor_x = 0;
            self.current_window.cursor_y = 0;
            self.clamp_cursor();
            self.sync_active_window_to_state();
            self.save_tab_snapshot_current();
            true
        } else {
            false
        }
    }

    pub fn open_in_new_buffer(&mut self, path: PathBuf) -> io::Result<usize> {
        let buf = Buffer::open_or_new(path)?;
        self.buffers.push(buf);
        let idx = self.buffers.len() - 1;
        self.set_current_buffer_id(idx);
        self.current_window.cursor_x = 0;
        self.current_window.cursor_y = 0;
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        Ok(idx)
    }

    pub fn quickfix_entries(&self) -> &[QuickfixEntry] {
        &self.quickfix_list
    }

    pub fn marks_summary(&self) -> String {
        if self.marks.is_empty() {
            return "no marks".to_string();
        }
        let mut items = self
            .marks
            .iter()
            .map(|(name, pos)| {
                let buf = self
                    .buffers
                    .get(pos.buffer_id)
                    .map(|b| b.display_name())
                    .unwrap_or_else(|| "[missing]".to_string());
                format!("{name} {}:{} {}", pos.line + 1, pos.col + 1, buf)
            })
            .collect::<Vec<_>>();
        items.sort();
        items.join(" | ")
    }

    pub fn jumps_summary(&self, max_items: usize) -> String {
        if self.jumplist.is_empty() {
            return "jumplist empty".to_string();
        }
        let start = self.jumplist.len().saturating_sub(max_items);
        self.jumplist
            .iter()
            .enumerate()
            .skip(start)
            .map(|(i, pos)| {
                let mark = if Some(i) == self.jumplist_index { '>' } else { ' ' };
                let buf = self
                    .buffers
                    .get(pos.buffer_id)
                    .map(|b| b.display_name())
                    .unwrap_or_else(|| "[missing]".to_string());
                format!("{mark}{}:{} {}", pos.line + 1, pos.col + 1, buf)
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }

    pub fn open_scratch_lines(&mut self, name: &str, lines: Vec<String>) {
        let text = if lines.is_empty() {
            String::new()
        } else {
            lines.join("\n")
        };
        self.open_scratch_text(name, &text, 0, 0);
    }

    pub fn open_scratch_text(&mut self, name: &str, text: &str, cursor_y: usize, cursor_x: usize) {
        let idx = if let Some((idx, _)) = self
            .buffers
            .iter()
            .enumerate()
            .find(|(_, b)| b.display_name() == name)
        {
            self.buffers[idx] = Buffer::scratch(name, text);
            idx
        } else {
            self.append_buffer(Buffer::scratch(name, text))
        };
        self.current_window.buffer_id = idx;
        self.current_window.cursor_y = cursor_y;
        self.current_window.cursor_x = cursor_x;
        self.current_window.row_offset = 0;
        self.current_window.col_offset = 0;
        self.mode = Mode::Normal;
        self.pending_normal = PendingNormal::None;
        self.clear_count();
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
    }

    fn find_window_index_by_buffer_name(&self, name: &str) -> Option<usize> {
        self.windows.iter().enumerate().find_map(|(i, w)| {
            let b = self.buffers.get(w.buffer_id)?;
            (b.display_name() == name).then_some(i)
        })
    }

    fn open_scratch_in_list_window(&mut self, name: &str, lines: Vec<String>, cursor_y: usize) {
        self.sync_active_window_to_state();
        if let Some(idx) = self.find_window_index_by_buffer_name(name) {
            let _ = self.focus_window_index(idx);
        } else {
            self.split_current_window(WindowLayout::Horizontal);
        }
        self.open_scratch_text(name, &lines.join("\n"), cursor_y, 0);
    }

    fn close_window_showing_buffer_name(&mut self, name: &str) -> bool {
        self.sync_active_window_to_state();
        let Some(target) = self.find_window_index_by_buffer_name(name) else {
            return false;
        };
        if self.windows.len() <= 1 {
            return false;
        }
        let origin = self.current_window_index;
        let _ = self.focus_window_index(target);
        if !self.close_current_window() {
            return false;
        }
        if origin != target && !self.windows.is_empty() {
            let mut idx = origin;
            if origin > target {
                idx -= 1;
            }
            let _ = self.focus_window_index(idx.min(self.windows.len().saturating_sub(1)));
        }
        true
    }

    fn focus_non_list_window_if_current_is(&mut self, list_name: &str) {
        if self.current_buffer().display_name() != list_name {
            return;
        }
        self.sync_active_window_to_state();
        if let Some((idx, _)) = self.windows.iter().enumerate().find(|(i, w)| {
            if *i == self.current_window_index {
                return false;
            }
            self.buffers
                .get(w.buffer_id)
                .map(|b| b.display_name() != list_name)
                .unwrap_or(false)
        }) {
            let _ = self.focus_window_index(idx);
        }
    }

    pub fn marks_lines(&self) -> Vec<String> {
        if self.marks.is_empty() {
            return vec!["marks: none".to_string()];
        }
        let mut out = vec!["marks".to_string()];
        let mut items = self
            .marks
            .iter()
            .map(|(name, pos)| {
                let buf = self
                    .buffers
                    .get(pos.buffer_id)
                    .map(|b| b.display_name())
                    .unwrap_or_else(|| "[missing]".to_string());
                format!(" {name}  {:>4}:{:<4} {buf}", pos.line + 1, pos.col + 1)
            })
            .collect::<Vec<_>>();
        items.sort();
        out.extend(items);
        out
    }

    pub fn jumps_lines(&self, max_items: usize) -> Vec<String> {
        if self.jumplist.is_empty() {
            return vec!["jumplist empty".to_string()];
        }
        let start = self.jumplist.len().saturating_sub(max_items);
        let mut out = vec![format!(
            "jumps (showing {} of {})",
            self.jumplist.len() - start,
            self.jumplist.len()
        )];
        out.extend(
            self.jumplist
                .iter()
                .enumerate()
                .skip(start)
                .map(|(i, pos)| {
                    let mark = if Some(i) == self.jumplist_index { '>' } else { ' ' };
                    let buf = self
                        .buffers
                        .get(pos.buffer_id)
                        .map(|b| b.display_name())
                        .unwrap_or_else(|| "[missing]".to_string());
                    format!("{mark} {:>4}:{:<4} {buf}", pos.line + 1, pos.col + 1)
                }),
        );
        out
    }

    pub fn registers_lines(&self) -> Vec<String> {
        let mut out = vec!["registers".to_string()];
        let fmt_text = |data: &YankBuffer| {
            let kind = if data.linewise { 'L' } else { 'C' };
            let text = data.text.replace('\n', "\\n");
            format!("{kind} \"{text}\"")
        };

        out.push(String::new());
        out.push("yank/delete registers".to_string());
        out.push(format!(" \"  {}", fmt_text(&self.yank)));
        out.push(format!(" 0  {}", fmt_text(&self.yank_register_0)));
        for i in 0..9 {
            if let Some(data) = self.numbered_registers.get(i) {
                out.push(format!(" {}  {}", i + 1, fmt_text(data)));
            }
        }

        let mut named_keys = self.named_registers.keys().copied().collect::<Vec<_>>();
        named_keys.sort_unstable();
        if !named_keys.is_empty() {
            out.push(String::new());
            out.push("named registers".to_string());
            for ch in named_keys {
                if let Some(data) = self.named_registers.get(&ch) {
                    out.push(format!(" {ch}  {}", fmt_text(data)));
                }
            }
        }

        let mut macro_keys = self.named_macros.keys().copied().collect::<Vec<_>>();
        macro_keys.sort_unstable();
        if !macro_keys.is_empty() {
            out.push(String::new());
            out.push("macros".to_string());
            for ch in macro_keys {
                if let Some(keys) = self.named_macros.get(&ch) {
                    out.push(format!(" {ch}  {} keys", keys.len()));
                }
            }
        }

        out
    }

    pub fn user_ex_command(&self, name: &str) -> Option<&str> {
        self.user_ex_commands.get(name).map(String::as_str)
    }

    pub fn define_user_ex_command(
        &mut self,
        name: impl Into<String>,
        rhs: impl Into<String>,
        overwrite: bool,
    ) -> Result<(), String> {
        let name = name.into();
        let rhs = rhs.into();
        if name.is_empty() {
            return Err("empty command name".to_string());
        }
        if rhs.trim().is_empty() {
            return Err("empty command body".to_string());
        }
        if !overwrite && self.user_ex_commands.contains_key(&name) {
            return Err(format!("command already exists: {name}"));
        }
        self.user_ex_commands.insert(name, rhs);
        Ok(())
    }

    pub fn user_ex_commands_lines(&self) -> Vec<String> {
        let mut out = vec!["user commands".to_string()];
        if self.user_ex_commands.is_empty() {
            out.push("(none)".to_string());
            return out;
        }
        let mut items = self
            .user_ex_commands
            .iter()
            .map(|(name, rhs)| format!("{name:<16} {rhs}"))
            .collect::<Vec<_>>();
        items.sort();
        out.extend(items);
        out
    }

    pub fn enter_ex_command_expansion(&mut self, max_depth: usize) -> bool {
        if self.ex_command_expansion_depth >= max_depth {
            return false;
        }
        self.ex_command_expansion_depth += 1;
        true
    }

    pub fn leave_ex_command_expansion(&mut self) {
        self.ex_command_expansion_depth = self.ex_command_expansion_depth.saturating_sub(1);
    }

    pub fn quickfix_is_open(&self) -> bool {
        self.quickfix_open
    }

    pub fn quickfix_lines(&self) -> Vec<String> {
        if self.quickfix_list.is_empty() {
            return vec!["quickfix empty".to_string()];
        }
        let mut out = vec![format!("quickfix {} items", self.quickfix_list.len())];
        for (i, e) in self.quickfix_list.iter().enumerate() {
            let name = self
                .buffers
                .get(e.buffer_id)
                .map(|b| b.display_name())
                .unwrap_or_else(|| "[missing]".to_string());
            let mark = if Some(i) == self.quickfix_index { '>' } else { ' ' };
            out.push(format!(
                "{mark}{:>4} {}:{}:{} {}",
                i + 1,
                name,
                e.line + 1,
                e.col + 1,
                e.text
            ));
        }
        out
    }

    pub fn quickfix_build_from_open_buffers(&mut self, pattern: &str) -> usize {
        let mut entries = Vec::new();
        if pattern.is_empty() {
            self.quickfix_list.clear();
            self.quickfix_index = None;
            return 0;
        }
        for (buffer_id, buf) in self.buffers.iter().enumerate() {
            for y in 0..buf.line_count() {
                let Some(line) = buf.line(y) else {
                    continue;
                };
                let mut start = 0usize;
                while start <= line.len() {
                    let Some(rel) = line[start..].find(pattern) else {
                        break;
                    };
                    let byte_idx = start + rel;
                    let col = line[..byte_idx].chars().count();
                    entries.push(QuickfixEntry {
                        buffer_id,
                        line: y,
                        col,
                        text: line.to_string(),
                    });
                    start = byte_idx.saturating_add(pattern.len());
                    if pattern.is_empty() {
                        break;
                    }
                }
            }
        }
        self.quickfix_list = entries;
        self.quickfix_index = if self.quickfix_list.is_empty() { None } else { Some(0) };
        self.quickfix_open = false;
        self.quickfix_list.len()
    }

    pub fn quickfix_open(&mut self) -> bool {
        if self.quickfix_list.is_empty() {
            return false;
        }
        self.quickfix_open = true;
        let cursor_y = self.quickfix_index.unwrap_or(0) + 1;
        let lines = self.quickfix_lines();
        self.open_scratch_in_list_window(SCRATCH_QUICKFIX, lines, cursor_y);
        true
    }

    pub fn quickfix_close(&mut self) {
        self.quickfix_open = false;
        let _ = self.close_window_showing_buffer_name(SCRATCH_QUICKFIX);
    }

    pub fn quickfix_summary(&self, max_items: usize) -> String {
        if self.quickfix_list.is_empty() {
            return "quickfix empty".to_string();
        }
        let mut parts = Vec::new();
        for (i, e) in self.quickfix_list.iter().take(max_items).enumerate() {
            let name = self
                .buffers
                .get(e.buffer_id)
                .map(|b| b.display_name())
                .unwrap_or_else(|| "[missing]".to_string());
            let mark = if Some(i) == self.quickfix_index { '>' } else { ' ' };
            parts.push(format!(
                "{mark}{}:{}:{} {}",
                name,
                e.line + 1,
                e.col + 1,
                e.text
            ));
        }
        if self.quickfix_list.len() > max_items {
            parts.push(format!("... ({} total)", self.quickfix_list.len()));
        }
        parts.join(" | ")
    }

    pub fn quickfix_current_index_1based(&self) -> Option<usize> {
        self.quickfix_index.map(|i| i + 1)
    }

    pub fn quickfix_len(&self) -> usize {
        self.quickfix_list.len()
    }

    pub fn quickfix_next(&mut self) -> bool {
        self.quickfix_step(1)
    }

    pub fn quickfix_prev(&mut self) -> bool {
        self.quickfix_step(-1)
    }

    fn quickfix_step(&mut self, delta: isize) -> bool {
        if self.quickfix_list.is_empty() {
            return false;
        }
        let len = self.quickfix_list.len() as isize;
        let cur = self.quickfix_index.unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        self.quickfix_index = Some(next);
        self.quickfix_jump_current()
    }

    pub fn quickfix_jump_current(&mut self) -> bool {
        let Some(idx) = self.quickfix_index else {
            return false;
        };
        let Some(entry) = self.quickfix_list.get(idx).cloned() else {
            return false;
        };
        self.push_jump_current();
        self.focus_non_list_window_if_current_is(SCRATCH_QUICKFIX);
        self.jump_to_buffer_position(entry.buffer_id, entry.line, entry.col)
    }

    pub fn location_list_build_from_current_buffer(&mut self, pattern: &str) -> usize {
        let buffer_id = self.current_window.buffer_id;
        let mut entries = Vec::new();
        if pattern.is_empty() {
            self.location_list.clear();
            self.location_index = None;
            return 0;
        }
        let Some(buf) = self.buffers.get(buffer_id) else {
            return 0;
        };
        for y in 0..buf.line_count() {
            let Some(line) = buf.line(y) else {
                continue;
            };
            let mut start = 0usize;
            while start <= line.len() {
                let Some(rel) = line[start..].find(pattern) else {
                    break;
                };
                let byte_idx = start + rel;
                let col = line[..byte_idx].chars().count();
                entries.push(QuickfixEntry {
                    buffer_id,
                    line: y,
                    col,
                    text: line.to_string(),
                });
                start = byte_idx.saturating_add(pattern.len());
            }
        }
        self.location_list = entries;
        self.location_index = if self.location_list.is_empty() { None } else { Some(0) };
        self.location_open = false;
        self.location_list.len()
    }

    pub fn location_open(&mut self) -> bool {
        if self.location_list.is_empty() {
            return false;
        }
        self.location_open = true;
        let cursor_y = self.location_index.unwrap_or(0) + 1;
        let lines = self.location_lines();
        self.open_scratch_in_list_window(SCRATCH_LOCATION, lines, cursor_y);
        true
    }

    pub fn location_close(&mut self) {
        self.location_open = false;
        let _ = self.close_window_showing_buffer_name(SCRATCH_LOCATION);
    }

    pub fn location_summary(&self, max_items: usize) -> String {
        if self.location_list.is_empty() {
            return "location list empty".to_string();
        }
        let mut parts = Vec::new();
        for (i, e) in self.location_list.iter().take(max_items).enumerate() {
            let name = self
                .buffers
                .get(e.buffer_id)
                .map(|b| b.display_name())
                .unwrap_or_else(|| "[missing]".to_string());
            let mark = if Some(i) == self.location_index { '>' } else { ' ' };
            parts.push(format!(
                "{mark}{}:{}:{} {}",
                name,
                e.line + 1,
                e.col + 1,
                e.text
            ));
        }
        if self.location_list.len() > max_items {
            parts.push(format!("... ({} total)", self.location_list.len()));
        }
        parts.join(" | ")
    }

    pub fn location_lines(&self) -> Vec<String> {
        if self.location_list.is_empty() {
            return vec!["location list empty".to_string()];
        }
        let mut out = vec![format!("location list {} items", self.location_list.len())];
        for (i, e) in self.location_list.iter().enumerate() {
            let name = self
                .buffers
                .get(e.buffer_id)
                .map(|b| b.display_name())
                .unwrap_or_else(|| "[missing]".to_string());
            let mark = if Some(i) == self.location_index { '>' } else { ' ' };
            out.push(format!(
                "{mark}{:>4} {}:{}:{} {}",
                i + 1,
                name,
                e.line + 1,
                e.col + 1,
                e.text
            ));
        }
        out
    }

    pub fn location_current_index_1based(&self) -> Option<usize> {
        self.location_index.map(|i| i + 1)
    }

    pub fn location_len(&self) -> usize {
        self.location_list.len()
    }

    pub fn location_next(&mut self) -> bool {
        self.location_step(1)
    }

    pub fn location_prev(&mut self) -> bool {
        self.location_step(-1)
    }

    fn location_step(&mut self, delta: isize) -> bool {
        if self.location_list.is_empty() {
            return false;
        }
        let len = self.location_list.len() as isize;
        let cur = self.location_index.unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        self.location_index = Some(next);
        self.location_jump_current()
    }

    pub fn location_jump_current(&mut self) -> bool {
        let Some(idx) = self.location_index else {
            return false;
        };
        let Some(entry) = self.location_list.get(idx).cloned() else {
            return false;
        };
        self.push_jump_current();
        self.focus_non_list_window_if_current_is(SCRATCH_LOCATION);
        self.jump_to_buffer_position(entry.buffer_id, entry.line, entry.col)
    }

    pub fn jump_to_buffer_position(&mut self, buffer_id: usize, line: usize, col: usize) -> bool {
        if buffer_id >= self.buffers.len() {
            return false;
        }
        self.set_current_buffer_id(buffer_id);
        self.current_window.cursor_y = line;
        self.current_window.cursor_x = col;
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        true
    }

    pub fn delete_buffer_current(&mut self) -> bool {
        self.delete_buffer_by_index(self.current_window.buffer_id)
    }

    pub fn delete_buffer_by_index_1based(&mut self, idx1: usize) -> bool {
        if idx1 == 0 {
            return false;
        }
        self.delete_buffer_by_index(idx1 - 1)
    }

    fn delete_buffer_by_index(&mut self, idx: usize) -> bool {
        if idx >= self.buffers.len() {
            return false;
        }
        self.save_tab_snapshot_current();
        if self.buffers.len() == 1 {
            self.buffers[0] = Buffer::new_empty();
            self.current_window.buffer_id = 0;
            self.current_window.cursor_x = 0;
            self.current_window.cursor_y = 0;
            self.clamp_cursor();
            self.sync_active_window_to_state();
            self.save_tab_snapshot_current();
            return true;
        }
        self.buffers.remove(idx);
        let replacement_idx = idx.min(self.buffers.len().saturating_sub(1));
        self.alternate_buffer_id = match self.alternate_buffer_id {
            Some(alt) if alt == idx => None,
            Some(alt) if alt > idx => Some(alt - 1),
            other => other,
        };

        for tab in &mut self.tabs {
            for w in &mut tab.windows {
                if w.buffer_id > idx {
                    w.buffer_id -= 1;
                } else if w.buffer_id == idx {
                    w.buffer_id = replacement_idx;
                    w.cursor_x = 0;
                    w.cursor_y = 0;
                    w.row_offset = 0;
                    w.col_offset = 0;
                }
                if let Some(buf) = self.buffers.get(w.buffer_id) {
                    w.clamp_to_buffer(buf);
                } else {
                    w.buffer_id = replacement_idx;
                    w.cursor_x = 0;
                    w.cursor_y = 0;
                    w.row_offset = 0;
                    w.col_offset = 0;
                }
            }
            if tab.windows.is_empty() {
                tab.windows.push(Window::new(replacement_idx));
                tab.current_window_index = 0;
                tab.layout = WindowLayout::Single;
            } else if tab.current_window_index >= tab.windows.len() {
                tab.current_window_index = tab.windows.len() - 1;
            }
            if tab.windows.len() == 1 {
                tab.layout = WindowLayout::Single;
            }
        }

        for e in &mut self.quickfix_list {
            if e.buffer_id > idx {
                e.buffer_id -= 1;
            }
        }
        self.quickfix_list.retain(|e| e.buffer_id != idx);
        self.quickfix_index = if self.quickfix_list.is_empty() {
            None
        } else {
            Some(self.quickfix_index.unwrap_or(0).min(self.quickfix_list.len() - 1))
        };

        for e in &mut self.location_list {
            if e.buffer_id > idx {
                e.buffer_id -= 1;
            }
        }
        self.location_list.retain(|e| e.buffer_id != idx);
        self.location_index = if self.location_list.is_empty() {
            None
        } else {
            Some(self.location_index.unwrap_or(0).min(self.location_list.len() - 1))
        };

        for pos in self.marks.values_mut() {
            if pos.buffer_id > idx {
                pos.buffer_id -= 1;
            }
        }
        self.marks.retain(|_, pos| pos.buffer_id != idx);

        for pos in &mut self.jumplist {
            if pos.buffer_id > idx {
                pos.buffer_id -= 1;
            }
        }
        self.jumplist.retain(|pos| pos.buffer_id != idx);
        self.jumplist_index = if self.jumplist.is_empty() {
            None
        } else {
            Some(self.jumplist_index.unwrap_or(0).min(self.jumplist.len() - 1))
        };

        if self.current_tab_index >= self.tabs.len() {
            self.current_tab_index = self.tabs.len().saturating_sub(1);
        }
        self.load_tab_snapshot_current();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        true
    }

    fn append_buffer(&mut self, buffer: Buffer) -> usize {
        self.buffers.push(buffer);
        self.buffers.len() - 1
    }

    fn focus_window_index(&mut self, idx: usize) -> bool {
        if idx >= self.windows.len() {
            return false;
        }
        self.current_window_index = idx;
        self.load_active_window_from_state();
        self.save_tab_snapshot_current();
        true
    }

    fn sync_active_window_to_state(&mut self) {
        if self.current_window_index >= self.windows.len() {
            self.windows.push(self.current_window.clone());
            self.current_window_index = self.windows.len() - 1;
        } else {
            self.windows[self.current_window_index] = self.current_window.clone();
        }
    }

    fn load_active_window_from_state(&mut self) {
        if self.windows.is_empty() {
            self.windows.push(Window::new(0));
            self.current_window_index = 0;
        }
        if self.current_window_index >= self.windows.len() {
            self.current_window_index = self.windows.len() - 1;
        }
        self.current_window = self.windows[self.current_window_index].clone();
        self.clamp_cursor();
    }

    fn save_tab_snapshot_current(&mut self) {
        self.sync_active_window_to_state();
        if self.tabs.is_empty() {
            self.tabs.push(TabPage {
                windows: self.windows.clone(),
                current_window_index: self.current_window_index,
                layout: self.window_layout,
            });
            self.current_tab_index = 0;
            return;
        }
        if self.current_tab_index >= self.tabs.len() {
            self.current_tab_index = self.tabs.len() - 1;
        }
        self.tabs[self.current_tab_index] = TabPage {
            windows: self.windows.clone(),
            current_window_index: self.current_window_index,
            layout: self.window_layout,
        };
    }

    fn load_tab_snapshot_current(&mut self) {
        if self.tabs.is_empty() {
            self.tabs.push(TabPage {
                windows: vec![self.current_window.clone()],
                current_window_index: 0,
                layout: WindowLayout::Single,
            });
            self.current_tab_index = 0;
        }
        let tab = self.tabs[self.current_tab_index].clone();
        self.windows = tab.windows;
        self.current_window_index = tab.current_window_index.min(self.windows.len().saturating_sub(1));
        self.window_layout = tab.layout;
        self.load_active_window_from_state();
        self.mode = Mode::Normal;
        self.pending_normal = PendingNormal::None;
    }

    pub fn reload_current_buffer(&mut self) -> io::Result<()> {
        self.current_buffer_mut().reload()?;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.clamp_cursor();
        self.sync_active_window_to_state();
        self.save_tab_snapshot_current();
        Ok(())
    }

    pub fn write_current_buffer(&mut self, path: Option<PathBuf>) -> io::Result<PathBuf> {
        self.current_buffer_mut().write(path)
    }

    pub fn write_all_buffers(&mut self) -> io::Result<usize> {
        let mut written = 0usize;
        for buf in &mut self.buffers {
            if buf.readonly || !buf.modifiable || buf.path.is_none() || !buf.modified {
                continue;
            }
            let _ = buf.write(None)?;
            written += 1;
        }
        Ok(written)
    }

    pub fn substitute_current_buffer_all_literal(
        &mut self,
        pattern: &str,
        replacement: &str,
        global: bool,
    ) -> Result<usize, String> {
        let last = self.current_buffer().line_count().saturating_sub(1);
        self.substitute_current_buffer_range_literal(0, last, pattern, replacement, global)
    }

    pub fn substitute_current_buffer_range_literal(
        &mut self,
        start_line: usize,
        end_line: usize,
        pattern: &str,
        replacement: &str,
        global: bool,
    ) -> Result<usize, String> {
        if pattern.is_empty() {
            return Err("empty pattern".to_string());
        }
        if self.current_buffer().readonly || !self.current_buffer().modifiable {
            return Err("buffer is readonly/modifiable=false".to_string());
        }
        if self.current_buffer().line_count() == 0 {
            return Ok(0);
        }
        let last = self.current_buffer().line_count() - 1;
        if start_line > end_line || end_line > last {
            return Err("invalid range".to_string());
        }
        let checkpoint = self.push_undo_snapshot();
        let replacements = self.with_current_mut(|buf, _win| {
            let mut total = 0usize;
            for line in buf.lines[start_line..=end_line].iter_mut() {
                if global {
                    let count = line.match_indices(pattern).count();
                    if count > 0 {
                        *line = line.replace(pattern, replacement);
                        total += count;
                    }
                } else if line.contains(pattern) {
                    *line = line.replacen(pattern, replacement, 1);
                    total += 1;
                }
            }
            if total > 0 {
                buf.modified = true;
            }
            total
        });
        self.finish_edit(checkpoint, replacements > 0);
        if replacements > 0 {
            Ok(replacements)
        } else {
            Ok(0)
        }
    }

    pub fn split_current_window(&mut self, layout: WindowLayout) -> bool {
        self.sync_active_window_to_state();
        let mut new_win = self.current_window.clone();
        new_win.row_offset = 0;
        new_win.col_offset = 0;
        let insert_at = self.current_window_index + 1;
        self.windows.insert(insert_at, new_win);
        self.current_window_index = insert_at;
        self.current_window = self.windows[self.current_window_index].clone();
        self.window_layout = layout;
        self.save_tab_snapshot_current();
        true
    }

    pub fn focus_next_window(&mut self) -> bool {
        if self.windows.is_empty() {
            return false;
        }
        self.sync_active_window_to_state();
        let next = (self.current_window_index + 1) % self.windows.len();
        self.focus_window_index(next)
    }

    pub fn focus_prev_window(&mut self) -> bool {
        if self.windows.is_empty() {
            return false;
        }
        self.sync_active_window_to_state();
        let cur = self.current_window_index;
        let prev = if cur == 0 { self.windows.len() - 1 } else { cur - 1 };
        self.focus_window_index(prev)
    }

    pub fn focus_first_window(&mut self) -> bool {
        if self.windows.is_empty() {
            return false;
        }
        self.sync_active_window_to_state();
        self.focus_window_index(0)
    }

    pub fn focus_last_window(&mut self) -> bool {
        if self.windows.is_empty() {
            return false;
        }
        self.sync_active_window_to_state();
        self.focus_window_index(self.windows.len() - 1)
    }

    pub fn focus_left_window(&mut self) -> bool {
        match self.window_layout {
            WindowLayout::Vertical => {
                if self.current_window_index == 0 {
                    false
                } else {
                    self.sync_active_window_to_state();
                    self.focus_window_index(self.current_window_index - 1)
                }
            }
            _ => self.focus_prev_window(),
        }
    }

    pub fn focus_right_window(&mut self) -> bool {
        match self.window_layout {
            WindowLayout::Vertical => {
                if self.current_window_index + 1 >= self.windows.len() {
                    false
                } else {
                    self.sync_active_window_to_state();
                    self.focus_window_index(self.current_window_index + 1)
                }
            }
            _ => self.focus_next_window(),
        }
    }

    pub fn focus_up_window(&mut self) -> bool {
        match self.window_layout {
            WindowLayout::Horizontal => {
                if self.current_window_index == 0 {
                    false
                } else {
                    self.sync_active_window_to_state();
                    self.focus_window_index(self.current_window_index - 1)
                }
            }
            _ => self.focus_prev_window(),
        }
    }

    pub fn focus_down_window(&mut self) -> bool {
        match self.window_layout {
            WindowLayout::Horizontal => {
                if self.current_window_index + 1 >= self.windows.len() {
                    false
                } else {
                    self.sync_active_window_to_state();
                    self.focus_window_index(self.current_window_index + 1)
                }
            }
            _ => self.focus_next_window(),
        }
    }

    pub fn close_current_window(&mut self) -> bool {
        if self.windows.len() <= 1 {
            return false;
        }
        self.sync_active_window_to_state();
        self.windows.remove(self.current_window_index);
        if self.current_window_index >= self.windows.len() {
            self.current_window_index = self.windows.len() - 1;
        }
        self.current_window = self.windows[self.current_window_index].clone();
        if self.windows.len() == 1 {
            self.window_layout = WindowLayout::Single;
        }
        self.clamp_cursor();
        self.save_tab_snapshot_current();
        true
    }

    pub fn close_other_windows(&mut self) -> bool {
        if self.windows.len() <= 1 {
            return false;
        }
        self.sync_active_window_to_state();
        let cur = self.current_window.clone();
        self.windows = vec![cur.clone()];
        self.current_window = cur;
        self.current_window_index = 0;
        self.window_layout = WindowLayout::Single;
        self.clamp_cursor();
        self.save_tab_snapshot_current();
        true
    }

    pub fn tabnew(&mut self, path: Option<PathBuf>) -> io::Result<()> {
        self.save_tab_snapshot_current();
        let buffer_id = match path {
            Some(path) => self.append_buffer(Buffer::open_or_new(path)?),
            None => self.append_buffer(Buffer::new_empty()),
        };
        let win = Window::new(buffer_id);
        let tab = TabPage {
            windows: vec![win.clone()],
            current_window_index: 0,
            layout: WindowLayout::Single,
        };
        self.tabs.push(tab);
        self.current_tab_index = self.tabs.len() - 1;
        self.windows = vec![win.clone()];
        self.current_window_index = 0;
        self.window_layout = WindowLayout::Single;
        self.current_window = win;
        self.mode = Mode::Normal;
        self.pending_normal = PendingNormal::None;
        self.clamp_cursor();
        self.save_tab_snapshot_current();
        Ok(())
    }

    pub fn tabnext(&mut self) -> bool {
        if self.tabs.is_empty() {
            return false;
        }
        self.save_tab_snapshot_current();
        self.current_tab_index = (self.current_tab_index + 1) % self.tabs.len();
        self.load_tab_snapshot_current();
        true
    }

    pub fn tabprev(&mut self) -> bool {
        if self.tabs.is_empty() {
            return false;
        }
        self.save_tab_snapshot_current();
        self.current_tab_index = if self.current_tab_index == 0 {
            self.tabs.len() - 1
        } else {
            self.current_tab_index - 1
        };
        self.load_tab_snapshot_current();
        true
    }

    pub fn tabfirst(&mut self) -> bool {
        if self.tabs.is_empty() {
            return false;
        }
        self.save_tab_snapshot_current();
        self.current_tab_index = 0;
        self.load_tab_snapshot_current();
        true
    }

    pub fn tablast(&mut self) -> bool {
        if self.tabs.is_empty() {
            return false;
        }
        self.save_tab_snapshot_current();
        self.current_tab_index = self.tabs.len() - 1;
        self.load_tab_snapshot_current();
        true
    }

    pub fn goto_tab_number_1based(&mut self, idx1: usize) -> bool {
        if idx1 == 0 || idx1 > self.tabs.len() {
            return false;
        }
        self.save_tab_snapshot_current();
        self.current_tab_index = idx1 - 1;
        self.load_tab_snapshot_current();
        true
    }

    pub fn close_tab_number_1based(&mut self, idx1: usize) -> bool {
        if idx1 == 0 || idx1 > self.tabs.len() || self.tabs.len() <= 1 {
            return false;
        }
        if idx1 - 1 == self.current_tab_index {
            return self.close_current_tab();
        }
        self.save_tab_snapshot_current();
        self.tabs.remove(idx1 - 1);
        if self.current_tab_index >= self.tabs.len() {
            self.current_tab_index = self.tabs.len() - 1;
        } else if self.current_tab_index > idx1 - 1 {
            self.current_tab_index -= 1;
        }
        self.load_tab_snapshot_current();
        true
    }

    pub fn tabonly(&mut self) -> bool {
        if self.tabs.is_empty() {
            return false;
        }
        self.save_tab_snapshot_current();
        let cur = self.tabs[self.current_tab_index].clone();
        self.tabs.clear();
        self.tabs.push(cur);
        self.current_tab_index = 0;
        self.load_tab_snapshot_current();
        true
    }

    pub fn tabmove_to_number_1based(&mut self, idx1: usize) -> bool {
        if self.tabs.is_empty() {
            return false;
        }
        self.save_tab_snapshot_current();
        let cur_idx = self.current_tab_index;
        let tab = self.tabs.remove(cur_idx);
        let target = idx1.saturating_sub(1).min(self.tabs.len());
        self.tabs.insert(target, tab);
        self.current_tab_index = target;
        self.load_tab_snapshot_current();
        true
    }

    pub fn tabs_lines(&mut self) -> Vec<String> {
        if self.tabs.is_empty() {
            return vec!["tabs: none".to_string()];
        }
        self.save_tab_snapshot_current();
        let mut out = vec![format!("tabs {}", self.tabs.len())];
        for (i, tab) in self.tabs.iter().enumerate() {
            let mark = if i == self.current_tab_index { '>' } else { ' ' };
            let win_idx = tab.current_window_index.min(tab.windows.len().saturating_sub(1));
            let buf_name = tab
                .windows
                .get(win_idx)
                .and_then(|w| self.buffers.get(w.buffer_id))
                .map(|b| b.display_name())
                .unwrap_or_else(|| "[missing]".to_string());
            out.push(format!(
                "{mark} {:>2}  wins={} {:?}  {}",
                i + 1,
                tab.windows.len(),
                tab.layout,
                buf_name
            ));
        }
        out
    }

    pub fn move_current_window_to_new_tab(&mut self) -> bool {
        self.save_tab_snapshot_current();
        if self.current_tab_index >= self.tabs.len() {
            return false;
        }
        let cur_tab_idx = self.current_tab_index;
        let cur_win_idx = self.tabs[cur_tab_idx]
            .current_window_index
            .min(self.tabs[cur_tab_idx].windows.len().saturating_sub(1));
        if self.tabs[cur_tab_idx].windows.len() <= 1 {
            return false;
        }
        let moved = self.tabs[cur_tab_idx].windows.remove(cur_win_idx);
        if self.tabs[cur_tab_idx].current_window_index >= self.tabs[cur_tab_idx].windows.len() {
            self.tabs[cur_tab_idx].current_window_index =
                self.tabs[cur_tab_idx].windows.len().saturating_sub(1);
        }
        if self.tabs[cur_tab_idx].windows.len() <= 1 {
            self.tabs[cur_tab_idx].layout = WindowLayout::Single;
        }

        let new_tab = TabPage {
            windows: vec![moved.clone()],
            current_window_index: 0,
            layout: WindowLayout::Single,
        };
        let insert_at = cur_tab_idx + 1;
        self.tabs.insert(insert_at, new_tab);
        self.current_tab_index = insert_at;
        self.load_tab_snapshot_current();
        true
    }

    pub fn close_current_tab(&mut self) -> bool {
        if self.tabs.len() <= 1 {
            return false;
        }
        self.save_tab_snapshot_current();
        self.tabs.remove(self.current_tab_index);
        if self.current_tab_index >= self.tabs.len() {
            self.current_tab_index = self.tabs.len() - 1;
        }
        self.load_tab_snapshot_current();
        true
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn request_quit(&mut self) {
        self.should_quit = true;
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub fn repl_prompt(&self) -> &'static str {
        match self.mode {
            Mode::Normal => "N",
            Mode::Insert => "I",
            Mode::Visual(_) => "V",
            Mode::CommandLine(_) => "C",
        }
    }

    pub fn ensure_visible(&mut self, view_rows: usize, view_cols: usize) {
        let view_rows = view_rows.max(1);
        let view_cols = view_cols.max(1);
        self.last_view_rows = view_rows;
        if self.current_window.wrap {
            let visual_cursor_row = self.wrapped_visual_row_for_cursor(view_cols);
            if visual_cursor_row < self.current_window.row_offset {
                self.current_window.row_offset = visual_cursor_row;
            } else if visual_cursor_row >= self.current_window.row_offset + view_rows {
                self.current_window.row_offset = visual_cursor_row + 1 - view_rows;
            }
            self.current_window.col_offset = 0;
        } else {
            if self.current_window.cursor_y < self.current_window.row_offset {
                self.current_window.row_offset = self.current_window.cursor_y;
            } else if self.current_window.cursor_y >= self.current_window.row_offset + view_rows {
                self.current_window.row_offset = self.current_window.cursor_y + 1 - view_rows;
            }

            if self.current_window.cursor_x < self.current_window.col_offset {
                self.current_window.col_offset = self.current_window.cursor_x;
            } else if self.current_window.cursor_x >= self.current_window.col_offset + view_cols {
                self.current_window.col_offset = self.current_window.cursor_x + 1 - view_cols;
            }
        }
        self.sync_active_window_to_state();
    }

    pub fn feed_keys(&mut self, keys: &[Key]) {
        for key in keys {
            if self.should_quit {
                break;
            }
            self.handle_key(key.clone());
        }
    }

    fn handle_key(&mut self, key: Key) {
        let record_macro_key = self.should_record_macro_key(&key);
        let record_key = if record_macro_key { Some(key.clone()) } else { None };
        match self.mode.clone() {
            Mode::Normal => self.handle_normal_key(key),
            Mode::Insert => self.handle_insert_key(key),
            Mode::Visual(_) => self.handle_visual_key(key),
            Mode::CommandLine(_) => self.handle_command_line_key(key),
        }
        if let Some(key) = record_key {
            self.record_current_macro_key(key);
        }
        self.clamp_cursor();
    }

    fn handle_normal_key(&mut self, key: Key) {
        if self.handle_pending_normal(&key) {
            return;
        }

        if let Key::Char(ch) = key {
            if ch.is_ascii_digit() {
                if ch == '0' && self.pending_count.is_none() {
                    // `0` without count stays line-start motion.
                } else {
                    self.push_count_digit(ch);
                    return;
                }
            }
        }

        match key {
            Key::Char('h') | Key::Left => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_left();
                }
            }
            Key::Char('j') | Key::Down => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_down();
                }
            }
            Key::Char('k') | Key::Up => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_up();
                }
            }
            Key::Char('l') | Key::Right => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_right();
                }
            }
            Key::Char('0') => {
                self.clear_count();
                self.move_line_start();
            }
            Key::Char('$') => {
                self.clear_count();
                self.move_line_end();
            }
            Key::Char('^') => {
                self.clear_count();
                self.move_first_nonblank();
            }
            Key::Char('H') => {
                self.clear_count();
                self.move_to_screen_line(ScreenLineTarget::Top);
            }
            Key::Char('M') => {
                self.clear_count();
                self.move_to_screen_line(ScreenLineTarget::Middle);
            }
            Key::Char('L') => {
                self.clear_count();
                self.move_to_screen_line(ScreenLineTarget::Bottom);
            }
            Key::Char('w') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_word_forward();
                }
            }
            Key::Char('b') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_word_backward();
                }
            }
            Key::Char('e') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.move_word_end();
                }
            }
            Key::Char('%') => {
                self.clear_count();
                if !self.jump_matching_bracket() {
                    self.set_status("no matching bracket");
                }
            }
            Key::Char('f') => {
                self.pending_normal = PendingNormal::FindCharForward;
                self.set_status("f...");
            }
            Key::Char('F') => {
                self.pending_normal = PendingNormal::FindCharBackward;
                self.set_status("F...");
            }
            Key::Char('t') => {
                self.pending_normal = PendingNormal::TillCharForward;
                self.set_status("t...");
            }
            Key::Char('T') => {
                self.pending_normal = PendingNormal::TillCharBackward;
                self.set_status("T...");
            }
            Key::Char(';') => {
                let n = self.take_count_or_one();
                self.repeat_find_char(false, n);
            }
            Key::Char(',') => {
                let n = self.take_count_or_one();
                self.repeat_find_char(true, n);
            }
            Key::Char('g') => {
                self.pending_normal = PendingNormal::G;
                self.set_status("g...");
            }
            Key::Char('z') => {
                self.pending_normal = PendingNormal::Z;
                self.set_status("z...");
            }
            Key::Char('Z') => {
                self.pending_normal = PendingNormal::BigZ;
                self.set_status("Z...");
            }
            Key::Char('D') => {
                self.pending_normal = PendingNormal::D;
                let _ = self.handle_pending_normal(&Key::Char('$'));
            }
            Key::Char('C') => {
                self.pending_normal = PendingNormal::C;
                let _ = self.handle_pending_normal(&Key::Char('$'));
            }
            Key::Char('Y') => {
                self.pending_normal = PendingNormal::Y;
                let _ = self.handle_pending_normal(&Key::Char('y'));
            }
            Key::Char('s') => {
                self.pending_normal = PendingNormal::C;
                let _ = self.handle_pending_normal(&Key::Char('l'));
            }
            Key::Char('S') => {
                self.pending_normal = PendingNormal::C;
                let _ = self.handle_pending_normal(&Key::Char('c'));
            }
            Key::Char('J') => {
                let count = self.take_count_or_one();
                let ok = self.join_lines_below(count);
                self.set_status(if ok { "join" } else { "cannot join" });
            }
            Key::Char('~') => {
                let count = self.take_count_or_one();
                let ok = self.toggle_case_under_cursor(count);
                self.set_status(if ok { "swapcase" } else { "nothing to toggle" });
            }
            Key::Char('G') => {
                self.push_jump_current();
                if let Some(count) = self.pending_count.take() {
                    let target = count.saturating_sub(1);
                    let last = self.current_buffer().line_count().saturating_sub(1);
                    self.set_cursor(target.min(last), 0);
                    self.set_status(format!("line {}", self.current_window.cursor_y + 1));
                } else {
                    self.move_buffer_end();
                    self.set_status("buffer end");
                }
            }
            Key::Char('d') => {
                self.pending_normal = PendingNormal::D;
                self.set_status("d...");
            }
            Key::Char('c') => {
                self.pending_normal = PendingNormal::C;
                self.set_status("c...");
            }
            Key::Char('y') => {
                self.pending_normal = PendingNormal::Y;
                self.set_status("y...");
            }
            Key::Char('v') => {
                self.mode = Mode::Visual(VisualState {
                    kind: VisualKind::Char,
                    anchor_x: self.current_window.cursor_x,
                    anchor_y: self.current_window.cursor_y,
                });
                self.set_status("-- VISUAL --");
            }
            Key::Char('V') => {
                self.mode = Mode::Visual(VisualState {
                    kind: VisualKind::Line,
                    anchor_x: 0,
                    anchor_y: self.current_window.cursor_y,
                });
                self.current_window.cursor_x = 0;
                self.set_status("-- VISUAL LINE --");
            }
            Key::Char('n') => self.repeat_search(false),
            Key::Char('N') => self.repeat_search(true),
            Key::Char('*') => self.search_word_under_cursor(SearchDirection::Forward),
            Key::Char('#') => self.search_word_under_cursor(SearchDirection::Backward),
            Key::Char('"') => {
                self.pending_normal = PendingNormal::RegisterPrefix;
                self.set_status("\"...");
            }
            Key::Char('q') => {
                self.clear_count();
                if self.recording_macro_reg.is_some() {
                    let _ = self.stop_macro_recording();
                } else {
                    self.pending_normal = PendingNormal::MacroRecordReg;
                    self.set_status("q...");
                }
            }
            Key::Char('@') => {
                self.pending_normal = PendingNormal::MacroPlayReg;
                self.set_status("@...");
            }
            Key::Char('m') => {
                self.pending_normal = PendingNormal::MarkSet;
                self.set_status("m...");
            }
            Key::Char('\'') => {
                self.pending_normal = PendingNormal::MarkJumpLine;
                self.set_status("'...");
            }
            Key::Char('`') => {
                self.pending_normal = PendingNormal::MarkJumpExact;
                self.set_status("`...");
            }
            Key::Char('r') => {
                self.pending_normal = PendingNormal::ReplaceChar;
                self.set_status("r...");
            }
            Key::Char('x') => {
                let n = self.take_count_or_one();
                let checkpoint = self.push_undo_snapshot();
                let (deleted, removed) = self.with_current_mut(|buf, win| {
                    let mut any = false;
                    let mut removed = String::new();
                    for _ in 0..n {
                        let ch = buf
                            .line(win.cursor_y)
                            .and_then(|line| line.chars().nth(win.cursor_x));
                        if let Some(ch) = ch {
                            if buf.delete_char(win.cursor_y, win.cursor_x) {
                                removed.push(ch);
                                any = true;
                            }
                        }
                    }
                    (any, removed)
                });
                if deleted && !removed.is_empty() {
                    self.store_delete_result(removed, false);
                }
                self.finish_edit(checkpoint, deleted);
                if deleted {
                    self.set_last_change_keys(Self::keys_with_count_prefix(n, [Key::Char('x')]));
                }
                self.set_status(if deleted { "deleted char" } else { "nothing to delete" });
            }
            Key::Char('p') => {
                let n = self.take_count_or_one();
                let mut any = false;
                for _ in 0..n {
                    any |= self.paste_after();
                }
                if any {
                    self.set_last_change_keys(Self::keys_with_count_prefix(n, [Key::Char('p')]));
                }
            }
            Key::Char('P') => {
                let n = self.take_count_or_one();
                let mut any = false;
                for _ in 0..n {
                    any |= self.paste_before();
                }
                if any {
                    self.set_last_change_keys(Self::keys_with_count_prefix(n, [Key::Char('P')]));
                }
            }
            Key::Char('u') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.undo();
                }
            }
            Key::Char('i') => {
                self.clear_count();
                self.mode = Mode::Insert;
                self.set_status("-- INSERT --");
            }
            Key::Char('a') => {
                self.clear_count();
                self.move_right_if_possible();
                self.mode = Mode::Insert;
                self.set_status("-- INSERT --");
            }
            Key::Char('A') => {
                self.clear_count();
                self.move_line_end();
                self.mode = Mode::Insert;
                self.set_status("-- INSERT --");
            }
            Key::Char('I') => {
                self.clear_count();
                self.move_first_nonblank();
                self.mode = Mode::Insert;
                self.set_status("-- INSERT --");
            }
            Key::Char('o') => {
                self.clear_count();
                let ok = self.with_current_mut(|buf, win| {
                    let idx = win.cursor_y + 1;
                    if buf.insert_line(idx, String::new()) {
                        win.cursor_y = idx;
                        win.cursor_x = 0;
                        true
                    } else {
                        false
                    }
                });
                if ok {
                    self.mode = Mode::Insert;
                    self.set_status("-- INSERT --");
                } else {
                    self.set_status("cannot open line");
                }
            }
            Key::Char('O') => {
                self.clear_count();
                let ok = self.with_current_mut(|buf, win| {
                    let idx = win.cursor_y;
                    if buf.insert_line(idx, String::new()) {
                        win.cursor_y = idx;
                        win.cursor_x = 0;
                        true
                    } else {
                        false
                    }
                });
                if ok {
                    self.mode = Mode::Insert;
                    self.set_status("-- INSERT --");
                } else {
                    self.set_status("cannot open line");
                }
            }
            Key::Char(':') => {
                self.clear_count();
                self.mode = Mode::CommandLine(CommandLineState::new(CommandLineKind::Ex));
                self.set_status(":");
            }
            Key::Char('/') => {
                self.clear_count();
                self.mode = Mode::CommandLine(CommandLineState::new(CommandLineKind::SearchForward));
                self.set_status("/");
            }
            Key::Char('?') => {
                self.clear_count();
                self.mode = Mode::CommandLine(CommandLineState::new(CommandLineKind::SearchBackward));
                self.set_status("?");
            }
            Key::Esc => {
                self.pending_normal = PendingNormal::None;
                self.clear_count();
                self.set_status("ready");
            }
            Key::Ctrl('w') => {
                self.pending_normal = PendingNormal::CtrlW;
                self.set_status("C-w...");
            }
            Key::Ctrl('r') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.redo();
                }
            }
            Key::Char('.') => {
                let n = self.take_count_or_one();
                self.repeat_last_change(n);
            }
            Key::Ctrl('d') => {
                let n = self.take_count_or_one();
                let step = self.page_step_half().saturating_mul(n);
                for _ in 0..step {
                    self.move_down();
                }
            }
            Key::Ctrl('u') => {
                let n = self.take_count_or_one();
                let step = self.page_step_half().saturating_mul(n);
                for _ in 0..step {
                    self.move_up();
                }
            }
            Key::Ctrl('f') => {
                let n = self.take_count_or_one();
                let step = self.page_step_full().saturating_mul(n);
                for _ in 0..step {
                    self.move_down();
                }
            }
            Key::Ctrl('b') => {
                let n = self.take_count_or_one();
                let step = self.page_step_full().saturating_mul(n);
                for _ in 0..step {
                    self.move_up();
                }
            }
            Key::Ctrl('e') => {
                let n = self.take_count_or_one();
                self.scroll_view_lines(n as isize);
            }
            Key::Ctrl('y') => {
                let n = self.take_count_or_one();
                self.scroll_view_lines(-(n as isize));
            }
            Key::Ctrl('o') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.jumplist_back(false);
                }
            }
            Key::Ctrl('i') => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.jumplist_forward(false);
                }
            }
            Key::Ctrl('^') | Key::Ctrl('6') => {
                self.clear_count();
                if self.switch_to_alternate_buffer() {
                    self.set_status(format!(
                        "buffer {}",
                        self.current_buffer().display_name()
                    ));
                } else {
                    self.set_status("no alternate buffer");
                }
            }
            Key::Tab => {
                let n = self.take_count_or_one();
                for _ in 0..n {
                    self.jumplist_forward(false);
                }
            }
            Key::Ctrl('c') => {
                self.request_quit();
                self.set_status("quit");
            }
            Key::Enter => self.handle_normal_enter(),
            Key::Backspace => {}
            Key::PageUp => {
                let n = self.take_count_or_one() * 10;
                for _ in 0..n {
                    self.move_up();
                }
            }
            Key::PageDown => {
                let n = self.take_count_or_one() * 10;
                for _ in 0..n {
                    self.move_down();
                }
            }
            Key::Ctrl(ch) => self.set_status(format!("unsupported normal ctrl: C-{ch}")),
            Key::Char(ch) => self.set_status(format!("unsupported normal key: {ch}")),
        }
    }

    fn handle_pending_normal(&mut self, key: &Key) -> bool {
        match self.pending_normal {
            PendingNormal::None => false,
            PendingNormal::RegisterPrefix => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch)
                        if matches!(
                            ch,
                            '"' | '_' | '+' | '*' | '0'..='9' | 'a'..='z' | 'A'..='Z'
                        ) =>
                    {
                        self.pending_register = Some(*ch);
                        self.set_status(format!("\"{ch}"));
                    }
                    _ => {
                        self.pending_register = None;
                        self.set_status("invalid register");
                    }
                }
                true
            }
            PendingNormal::MacroRecordReg => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) if ch.is_ascii_alphabetic() => {
                        self.start_macro_recording(*ch);
                    }
                    _ => self.set_status("macro register must be a-z/A-Z"),
                }
                true
            }
            PendingNormal::MacroPlayReg => {
                self.pending_normal = PendingNormal::None;
                let count = self.take_count_or_one();
                match key {
                    Key::Char('@') => {
                        if let Some(reg) = self.last_played_macro_reg {
                            let _ = self.play_macro(reg, count);
                        } else {
                            self.set_status("no previous macro");
                        }
                    }
                    Key::Char(ch) if ch.is_ascii_alphabetic() => {
                        let _ = self.play_macro(*ch, count);
                    }
                    _ => self.set_status("macro register must be a-z/A-Z or @"),
                }
                true
            }
            PendingNormal::G => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char('g') => {
                        if let Some(count) = self.pending_count.take() {
                            self.push_jump_current();
                            let target = count.saturating_sub(1);
                            let last = self.current_buffer().line_count().saturating_sub(1);
                            self.set_cursor(target.min(last), 0);
                            self.set_status(format!("line {}", self.current_window.cursor_y + 1));
                        } else {
                            self.push_jump_current();
                            self.move_buffer_start();
                            self.set_status("buffer start");
                        }
                    }
                    Key::Char('f') => {
                        self.clear_count();
                        self.open_file_under_cursor();
                    }
                    Key::Char('*') => {
                        self.clear_count();
                        self.search_word_under_cursor(SearchDirection::Forward);
                    }
                    Key::Char('#') => {
                        self.clear_count();
                        self.search_word_under_cursor(SearchDirection::Backward);
                    }
                    Key::Char('t') => {
                        let n = self.take_count_or_one();
                        let mut ok = false;
                        for _ in 0..n {
                            ok = self.tabnext();
                        }
                        if ok {
                            self.set_status(format!("tab {}/{}", self.current_tab_number(), self.tab_count()));
                        } else {
                            self.set_status("tabnext failed");
                        }
                    }
                    Key::Char('T') => {
                        let n = self.take_count_or_one();
                        let mut ok = false;
                        for _ in 0..n {
                            ok = self.tabprev();
                        }
                        if ok {
                            self.set_status(format!("tab {}/{}", self.current_tab_number(), self.tab_count()));
                        } else {
                            self.set_status("tabprev failed");
                        }
                    }
                    _ => {
                        self.clear_count();
                        self.set_status("unsupported g-command");
                    }
                }
                true
            }
            PendingNormal::Z => {
                self.pending_normal = PendingNormal::None;
                self.clear_count();
                match key {
                    Key::Char('z') => {
                        self.recenter_cursor(ScreenLineTarget::Middle);
                        self.set_status("zz");
                    }
                    Key::Char('t') => {
                        self.recenter_cursor(ScreenLineTarget::Top);
                        self.set_status("zt");
                    }
                    Key::Char('b') => {
                        self.recenter_cursor(ScreenLineTarget::Bottom);
                        self.set_status("zb");
                    }
                    _ => self.set_status("unsupported z-command"),
                }
                true
            }
            PendingNormal::BigZ => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char('Z') => {
                        ex::execute(self, ":wq");
                    }
                    Key::Char('Q') => {
                        ex::execute(self, ":q!");
                    }
                    _ => self.set_status("unsupported Z-command"),
                }
                true
            }
            PendingNormal::D => {
                if let Key::Char(ch) = key {
                    if ch.is_ascii_digit() && (*ch != '0' || self.pending_count.is_some()) {
                        self.push_count_digit(*ch);
                        return true;
                    }
                }
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char('d') => {
                        let count = self.take_count_or_one();
                        let checkpoint = self.push_undo_snapshot();
                        let (deleted, removed_lines) = self.with_current_mut(|buf, win| {
                            let y = win.cursor_y;
                            let mut removed_acc = Vec::new();
                            for _ in 0..count {
                                if let Some(line) = buf.delete_line(y) {
                                    removed_acc.push(line);
                                } else {
                                    break;
                                }
                            }
                            let ok = !removed_acc.is_empty();
                            if ok {
                                if win.cursor_y >= buf.line_count() {
                                    win.cursor_y = buf.line_count().saturating_sub(1);
                                }
                                let max_x = buf.line_len_chars(win.cursor_y);
                                win.cursor_x = win.cursor_x.min(max_x);
                            }
                            (ok, removed_acc)
                        });
                        if !removed_lines.is_empty() {
                            self.store_delete_result(removed_lines.join("\n"), true);
                        }
                        self.finish_edit(checkpoint, deleted);
                        if deleted {
                            self.set_last_change_keys(Self::keys_with_count_prefix(
                                count,
                                [Key::Char('d'), Key::Char('d')],
                            ));
                        }
                        self.set_status(if deleted { "deleted line" } else { "cannot delete line" });
                    }
                    Key::Char('l') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (deleted, removed) = self.with_current_mut(|buf, win| {
                            let ch = buf
                                .line(win.cursor_y)
                                .and_then(|line| line.chars().nth(win.cursor_x))
                                .map(|c| c.to_string());
                            let ok = buf.delete_char(win.cursor_y, win.cursor_x);
                            (ok, ch)
                        });
                        if deleted {
                            if let Some(text) = removed {
                                self.store_delete_result(text, false);
                            }
                        }
                        self.finish_edit(checkpoint, deleted);
                        if deleted {
                            self.set_last_change_keys(vec![Key::Char('d'), Key::Char('l')]);
                        }
                        self.set_status(if deleted { "d l" } else { "nothing to delete" });
                    }
                    Key::Char('h') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (deleted, removed) = self.with_current_mut(|buf, win| {
                            if win.cursor_x == 0 {
                                return (false, None);
                            }
                            let x = win.cursor_x - 1;
                            let ch = buf
                                .line(win.cursor_y)
                                .and_then(|line| line.chars().nth(x))
                                .map(|c| c.to_string());
                            win.cursor_x -= 1;
                            let ok = buf.delete_char(win.cursor_y, win.cursor_x);
                            (ok, ch)
                        });
                        if deleted {
                            if let Some(text) = removed {
                                self.store_delete_result(text, false);
                            }
                        }
                        self.finish_edit(checkpoint, deleted);
                        if deleted {
                            self.set_last_change_keys(vec![Key::Char('d'), Key::Char('h')]);
                        }
                        self.set_status(if deleted { "d h" } else { "nothing to delete" });
                    }
                    Key::Char('$') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (deleted, removed) = self.with_current_mut(|buf, win| {
                            let removed = buf.line(win.cursor_y).map(|line| {
                                line.chars().skip(win.cursor_x).collect::<String>()
                            });
                            let ok = buf.delete_to_eol(win.cursor_y, win.cursor_x);
                            (ok, removed)
                        });
                        if deleted {
                            if let Some(text) = removed {
                                if !text.is_empty() {
                                    self.store_delete_result(text, false);
                                }
                            }
                        }
                        self.finish_edit(checkpoint, deleted);
                        if deleted {
                            self.set_last_change_keys(vec![Key::Char('d'), Key::Char('$')]);
                        }
                        self.set_status(if deleted { "d $" } else { "nothing to delete" });
                    }
                    Key::Char('w') => {
                        let deleted = self.delete_word_motion(DirectionMotion::Forward);
                        if deleted {
                            self.set_last_change_keys(vec![Key::Char('d'), Key::Char('w')]);
                        }
                        self.set_status(if deleted { "dw" } else { "nothing to delete" });
                    }
                    Key::Char('b') => {
                        let deleted = self.delete_word_motion(DirectionMotion::Backward);
                        if deleted {
                            self.set_last_change_keys(vec![Key::Char('d'), Key::Char('b')]);
                        }
                        self.set_status(if deleted { "db" } else { "nothing to delete" });
                    }
                    Key::Char('i') => {
                        self.pending_normal = PendingNormal::DTextObjInner;
                        self.set_status("di...");
                        return true;
                    }
                    Key::Char('a') => {
                        self.pending_normal = PendingNormal::DTextObjAround;
                        self.set_status("da...");
                        return true;
                    }
                    Key::Char('j') => {
                        let count = self.take_count_or_one();
                        let checkpoint = self.push_undo_snapshot();
                        let (deleted, removed_lines) = self.with_current_mut(|buf, win| {
                            if buf.line_count() == 0 {
                                return (false, Vec::new());
                            }
                            let start = win.cursor_y;
                            let end = (win.cursor_y + count).min(buf.line_count().saturating_sub(1));
                            let mut removed = Vec::new();
                            for _ in start..=end {
                                if let Some(line) = buf.delete_line(start) {
                                    removed.push(line);
                                } else {
                                    break;
                                }
                            }
                            let ok = !removed.is_empty();
                            if ok {
                                win.cursor_y = start.min(buf.line_count().saturating_sub(1));
                                win.cursor_x = 0;
                            }
                            (ok, removed)
                        });
                        if !removed_lines.is_empty() {
                            self.store_delete_result(removed_lines.join("\n"), true);
                        }
                        self.finish_edit(checkpoint, deleted);
                        if deleted {
                            self.set_last_change_keys(Self::keys_with_count_prefix(
                                count,
                                [Key::Char('d'), Key::Char('j')],
                            ));
                        }
                        self.set_status(if deleted { "dj" } else { "cannot delete lines" });
                    }
                    Key::Char('k') => {
                        let count = self.take_count_or_one();
                        let checkpoint = self.push_undo_snapshot();
                        let (deleted, removed_lines) = self.with_current_mut(|buf, win| {
                            if buf.line_count() == 0 {
                                return (false, Vec::new());
                            }
                            let end = win.cursor_y.min(buf.line_count().saturating_sub(1));
                            let start = end.saturating_sub(count);
                            let mut removed = Vec::new();
                            for _ in start..=end {
                                if let Some(line) = buf.delete_line(start) {
                                    removed.push(line);
                                } else {
                                    break;
                                }
                            }
                            let ok = !removed.is_empty();
                            if ok {
                                win.cursor_y = start.min(buf.line_count().saturating_sub(1));
                                win.cursor_x = 0;
                            }
                            (ok, removed)
                        });
                        if !removed_lines.is_empty() {
                            self.store_delete_result(removed_lines.join("\n"), true);
                        }
                        self.finish_edit(checkpoint, deleted);
                        if deleted {
                            self.set_last_change_keys(Self::keys_with_count_prefix(
                                count,
                                [Key::Char('d'), Key::Char('k')],
                            ));
                        }
                        self.set_status(if deleted { "dk" } else { "cannot delete lines" });
                    }
                    _ => {
                        self.clear_count();
                        self.set_status(
                            "unsupported d-motion (implemented: dd, dh, dl, d$, dw, db, dj, dk)",
                        );
                    }
                }
                true
            }
            PendingNormal::Y => {
                if let Key::Char(ch) = key {
                    if ch.is_ascii_digit() && (*ch != '0' || self.pending_count.is_some()) {
                        self.push_count_digit(*ch);
                        return true;
                    }
                }
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char('y') => {
                        let count = self.take_count_or_one();
                        let start = self.current_window.cursor_y;
                        let end = (start + count)
                            .min(self.current_buffer().line_count())
                            .saturating_sub(1);
                        let lines = (start..=end)
                            .filter_map(|y| self.current_buffer().line(y).map(ToString::to_string))
                            .collect::<Vec<_>>();
                        if !lines.is_empty() {
                            self.store_yank_result(lines.join("\n"), true);
                            self.set_status("yanked line");
                        } else {
                            self.set_status("cannot yank line");
                        }
                    }
                    Key::Char('w') => {
                        let ok = self.yank_word_motion(DirectionMotion::Forward);
                        self.set_status(if ok { "yw" } else { "nothing to yank" });
                    }
                    Key::Char('b') => {
                        let ok = self.yank_word_motion(DirectionMotion::Backward);
                        self.set_status(if ok { "yb" } else { "nothing to yank" });
                    }
                    Key::Char('i') => {
                        self.pending_normal = PendingNormal::YTextObjInner;
                        self.set_status("yi...");
                        return true;
                    }
                    Key::Char('a') => {
                        self.pending_normal = PendingNormal::YTextObjAround;
                        self.set_status("ya...");
                        return true;
                    }
                    _ => {
                        self.clear_count();
                        self.set_status("unsupported y-motion (implemented: yy, yw, yb)");
                    }
                }
                true
            }
            PendingNormal::C => {
                if let Key::Char(ch) = key {
                    if ch.is_ascii_digit() && (*ch != '0' || self.pending_count.is_some()) {
                        self.push_count_digit(*ch);
                        return true;
                    }
                }
                self.pending_normal = PendingNormal::None;
                let changed = match key {
                    Key::Char('c') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (ok, removed_line) = self.with_current_mut(|buf, win| {
                            let y = win.cursor_y;
                            let removed = buf.delete_line(y);
                            let ok = removed.is_some();
                            if ok {
                                let insert_y = win.cursor_y.min(buf.line_count());
                                let _ = buf.insert_line(insert_y, String::new());
                                if win.cursor_y >= buf.line_count() {
                                    win.cursor_y = buf.line_count().saturating_sub(1);
                                }
                                win.cursor_x = 0;
                            }
                            (ok, removed)
                        });
                        if ok {
                            if let Some(line) = removed_line {
                                self.store_delete_result(line, true);
                            }
                        }
                        self.finish_edit(checkpoint, ok);
                        ok
                    }
                    Key::Char('l') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (ok, removed) = self.with_current_mut(|buf, win| {
                            let ch = buf
                                .line(win.cursor_y)
                                .and_then(|line| line.chars().nth(win.cursor_x))
                                .map(|c| c.to_string());
                            let ok = buf.delete_char(win.cursor_y, win.cursor_x);
                            (ok, ch)
                        });
                        if ok {
                            if let Some(text) = removed {
                                self.store_delete_result(text, false);
                            }
                        }
                        self.finish_edit(checkpoint, ok);
                        ok
                    }
                    Key::Char('h') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (ok, removed) = self.with_current_mut(|buf, win| {
                            if win.cursor_x == 0 {
                                return (false, None);
                            }
                            let x = win.cursor_x - 1;
                            let ch = buf
                                .line(win.cursor_y)
                                .and_then(|line| line.chars().nth(x))
                                .map(|c| c.to_string());
                            win.cursor_x -= 1;
                            let ok = buf.delete_char(win.cursor_y, win.cursor_x);
                            (ok, ch)
                        });
                        if ok {
                            if let Some(text) = removed {
                                self.store_delete_result(text, false);
                            }
                        }
                        self.finish_edit(checkpoint, ok);
                        ok
                    }
                    Key::Char('$') => {
                        let checkpoint = self.push_undo_snapshot();
                        let (ok, removed) = self.with_current_mut(|buf, win| {
                            let removed = buf.line(win.cursor_y).map(|line| {
                                line.chars().skip(win.cursor_x).collect::<String>()
                            });
                            let ok = buf.delete_to_eol(win.cursor_y, win.cursor_x);
                            (ok, removed)
                        });
                        if ok {
                            if let Some(text) = removed {
                                if !text.is_empty() {
                                    self.store_delete_result(text, false);
                                }
                            }
                        }
                        self.finish_edit(checkpoint, ok);
                        ok
                    }
                    Key::Char('w') => self.delete_word_motion(DirectionMotion::Forward),
                    Key::Char('b') => self.delete_word_motion(DirectionMotion::Backward),
                    Key::Char('i') => {
                        self.pending_normal = PendingNormal::CTextObjInner;
                        self.set_status("ci...");
                        return true;
                    }
                    Key::Char('a') => {
                        self.pending_normal = PendingNormal::CTextObjAround;
                        self.set_status("ca...");
                        return true;
                    }
                    _ => {
                        self.clear_count();
                        self.set_status("unsupported c-motion (implemented: cc, ch, cl, c$, cw, cb)");
                        return true;
                    }
                };
                if changed {
                    self.mode = Mode::Insert;
                    self.set_status("-- INSERT --");
                } else {
                    self.set_status("nothing to change");
                }
                true
            }
            PendingNormal::CtrlW => {
                self.pending_normal = PendingNormal::None;
                let count = self.take_count_or_one();
                match key {
                    Key::Char('w') => {
                        let mut ok = false;
                        for _ in 0..count {
                            ok = self.focus_next_window();
                        }
                        if ok {
                            self.set_status(format!(
                                "window {}/{}",
                                self.current_window_index + 1,
                                self.window_count()
                            ));
                        } else {
                            self.set_status("no other window");
                        }
                    }
                    Key::Char('W') => {
                        let mut ok = false;
                        for _ in 0..count {
                            ok = self.focus_prev_window();
                        }
                        if ok {
                            self.set_status(format!(
                                "window {}/{}",
                                self.current_window_index + 1,
                                self.window_count()
                            ));
                        } else {
                            self.set_status("no other window");
                        }
                    }
                    Key::Ctrl('w') => {
                        let mut ok = false;
                        for _ in 0..count {
                            ok = self.focus_next_window();
                        }
                        if ok {
                            self.set_status(format!(
                                "window {}/{}",
                                self.current_window_index + 1,
                                self.window_count()
                            ));
                        } else {
                            self.set_status("no other window");
                        }
                    }
                    Key::Char('h') => self.repeat_focus_dir(count, Editor::focus_left_window),
                    Key::Char('j') => self.repeat_focus_dir(count, Editor::focus_down_window),
                    Key::Char('k') => self.repeat_focus_dir(count, Editor::focus_up_window),
                    Key::Char('l') => self.repeat_focus_dir(count, Editor::focus_right_window),
                    Key::Char('p') => self.repeat_focus_dir(count, Editor::focus_prev_window),
                    Key::Char('t') => {
                        let ok = self.focus_first_window();
                        if ok {
                            self.set_status(format!(
                                "window {}/{}",
                                self.current_window_index + 1,
                                self.window_count()
                            ));
                        } else {
                            self.set_status("no window");
                        }
                    }
                    Key::Char('b') => {
                        let ok = self.focus_last_window();
                        if ok {
                            self.set_status(format!(
                                "window {}/{}",
                                self.current_window_index + 1,
                                self.window_count()
                            ));
                        } else {
                            self.set_status("no window");
                        }
                    }
                    Key::Char('=') => {
                        self.sync_active_window_to_state();
                        self.save_tab_snapshot_current();
                        self.set_status("equalize windows");
                    }
                    Key::Char('s') => {
                        for _ in 0..count {
                            self.split_current_window(WindowLayout::Horizontal);
                        }
                        self.set_status(format!("split ({})", self.window_count()));
                    }
                    Key::Char('v') => {
                        for _ in 0..count {
                            self.split_current_window(WindowLayout::Vertical);
                        }
                        self.set_status(format!("vsplit ({})", self.window_count()));
                    }
                    Key::Char('c') | Key::Char('q') => {
                        let mut closed = false;
                        for _ in 0..count {
                            closed = self.close_current_window();
                            if !closed {
                                break;
                            }
                        }
                        self.set_status(if closed { "closed window" } else { "cannot close window" });
                    }
                    Key::Char('o') => {
                        let ok = self.close_other_windows();
                        self.set_status(if ok { "only" } else { "cannot close other windows" });
                    }
                    Key::Char('T') => {
                        let ok = self.move_current_window_to_new_tab();
                        if ok {
                            self.set_status(format!("tab {}/{}", self.current_tab_number(), self.tab_count()));
                        } else {
                            self.set_status("cannot move window to tab");
                        }
                    }
                    _ => self.set_status("unsupported Ctrl-w command"),
                }
                true
            }
            PendingNormal::DTextObjInner | PendingNormal::DTextObjAround => {
                let around = matches!(self.pending_normal, PendingNormal::DTextObjAround);
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) if matches!(ch, 'w' | 'p' | '"' | '`' | ')' | ']' | '}') => {
                        self.clear_count();
                        let ok = self.delete_text_object_key(*ch, around);
                        if ok {
                            self.set_last_change_keys(vec![
                                Key::Char('d'),
                                Key::Char(if around { 'a' } else { 'i' }),
                                Key::Char(*ch),
                            ]);
                        }
                        self.set_status(if ok {
                            if around {
                                format!("da{ch}")
                            } else {
                                format!("di{ch}")
                            }
                        } else {
                            "text object not found".to_string()
                        });
                    }
                    _ => {
                        self.clear_count();
                        self.set_status(
                            "unsupported text object (implemented: iw/aw, ip/ap, i\"/a\", i`/a`, i)/a), i]/a], i}/a})",
                        );
                    }
                }
                true
            }
            PendingNormal::YTextObjInner | PendingNormal::YTextObjAround => {
                let around = matches!(self.pending_normal, PendingNormal::YTextObjAround);
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) if matches!(ch, 'w' | 'p' | '"' | '`' | ')' | ']' | '}') => {
                        self.clear_count();
                        let ok = self.yank_text_object_key(*ch, around);
                        self.set_status(if ok {
                            if around {
                                format!("ya{ch}")
                            } else {
                                format!("yi{ch}")
                            }
                        } else {
                            "text object not found".to_string()
                        });
                    }
                    _ => {
                        self.clear_count();
                        self.set_status(
                            "unsupported text object (implemented: iw/aw, ip/ap, i\"/a\", i`/a`, i)/a), i]/a], i}/a})",
                        );
                    }
                }
                true
            }
            PendingNormal::CTextObjInner | PendingNormal::CTextObjAround => {
                let around = matches!(self.pending_normal, PendingNormal::CTextObjAround);
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) if matches!(ch, 'w' | 'p' | '"' | '`' | ')' | ']' | '}') => {
                        self.clear_count();
                        let ok = self.delete_text_object_key(*ch, around);
                        if ok {
                            self.mode = Mode::Insert;
                            self.set_status("-- INSERT --");
                        } else {
                            self.set_status("text object not found");
                        }
                    }
                    _ => {
                        self.clear_count();
                        self.set_status(
                            "unsupported text object (implemented: iw/aw, ip/ap, i\"/a\", i`/a`, i)/a), i]/a], i}/a})",
                        );
                    }
                }
                true
            }
            PendingNormal::FindCharForward
            | PendingNormal::FindCharBackward
            | PendingNormal::TillCharForward
            | PendingNormal::TillCharBackward => {
                let pending = self.pending_normal;
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) => {
                        let count = self.take_count_or_one();
                        let (direction, till) = match pending {
                            PendingNormal::FindCharForward => (FindDirection::Forward, false),
                            PendingNormal::FindCharBackward => (FindDirection::Backward, false),
                            PendingNormal::TillCharForward => (FindDirection::Forward, true),
                            PendingNormal::TillCharBackward => (FindDirection::Backward, true),
                            _ => unreachable!(),
                        };
                        if self.find_char_motion(*ch, direction, till, count) {
                            self.last_find = Some(FindState {
                                target: *ch,
                                direction,
                                till,
                            });
                        } else {
                            self.set_status("char not found");
                        }
                    }
                    _ => {
                        self.clear_count();
                        self.set_status("find expects a character");
                    }
                }
                true
            }
            PendingNormal::ReplaceChar => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) => {
                        let n = self.take_count_or_one();
                        let checkpoint = self.push_undo_snapshot();
                        let replaced = self.with_current_mut(|buf, win| {
                            let mut any = false;
                            let y = win.cursor_y;
                            let start_x = win.cursor_x;
                            for i in 0..n {
                                any |= buf.replace_char(y, start_x + i, *ch);
                            }
                            any
                        });
                        self.finish_edit(checkpoint, replaced);
                        if replaced {
                            self.set_last_change_keys(Self::keys_with_count_prefix(
                                n,
                                [Key::Char('r'), Key::Char(*ch)],
                            ));
                        }
                        self.set_status(if replaced { "replace" } else { "nothing to replace" });
                    }
                    _ => {
                        self.clear_count();
                        self.set_status("r expects a character");
                    }
                }
                true
            }
            PendingNormal::MarkSet => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char(ch) if ch.is_ascii_alphabetic() => {
                        self.set_mark(*ch);
                        self.set_status(format!("mark {} set", ch));
                    }
                    _ => self.set_status("mark name must be a-z/A-Z"),
                }
                true
            }
            PendingNormal::MarkJumpLine => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char('\'') => {
                        self.jumplist_back(true);
                    }
                    Key::Char(ch) => {
                        self.jump_to_mark(*ch, true);
                    }
                    _ => self.set_status("invalid mark jump"),
                }
                true
            }
            PendingNormal::MarkJumpExact => {
                self.pending_normal = PendingNormal::None;
                match key {
                    Key::Char('`') => {
                        self.jumplist_back(false);
                    }
                    Key::Char(ch) => {
                        self.jump_to_mark(*ch, false);
                    }
                    _ => self.set_status("invalid mark jump"),
                }
                true
            }
        }
    }

    fn handle_insert_key(&mut self, key: Key) {
        match key {
            Key::Esc => {
                self.mode = Mode::Normal;
                if self.current_window.cursor_x > 0 {
                    self.current_window.cursor_x -= 1;
                }
                self.set_status("normal");
            }
            Key::Ctrl('c') => {
                self.mode = Mode::Normal;
                self.set_status("normal");
            }
            Key::Enter => {
                let checkpoint = self.push_undo_snapshot();
                let ok = self.with_current_mut(|buf, win| {
                    if let Some((y, x)) = buf.insert_newline(win.cursor_y, win.cursor_x) {
                        win.cursor_y = y;
                        win.cursor_x = x;
                        true
                    } else {
                        false
                    }
                });
                self.finish_edit(checkpoint, ok);
                if !ok {
                    self.set_status("newline insert failed");
                }
            }
            Key::Backspace => {
                let checkpoint = self.push_undo_snapshot();
                let ok = self.with_current_mut(|buf, win| {
                    if let Some((y, x)) = buf.backspace(win.cursor_y, win.cursor_x) {
                        win.cursor_y = y;
                        win.cursor_x = x;
                        true
                    } else {
                        false
                    }
                });
                self.finish_edit(checkpoint, ok);
                if !ok {
                    self.set_status("backspace failed");
                }
            }
            Key::Left => self.move_left(),
            Key::Right => self.move_right(),
            Key::Up => self.move_up(),
            Key::Down => self.move_down(),
            Key::PageUp => {
                for _ in 0..10 {
                    self.move_up();
                }
            }
            Key::PageDown => {
                for _ in 0..10 {
                    self.move_down();
                }
            }
            Key::Tab => {
                let tabstop = self.current_tabstop();
                let checkpoint = self.push_undo_snapshot();
                let ok = self.with_current_mut(|buf, win| {
                    let spaces = " ".repeat(tabstop);
                    let ok = buf.insert_str(win.cursor_y, win.cursor_x, &spaces);
                    if ok {
                        win.cursor_x += tabstop;
                    }
                    ok
                });
                self.finish_edit(checkpoint, ok);
            }
            Key::Char(ch) => {
                let checkpoint = self.push_undo_snapshot();
                let ok = self.with_current_mut(|buf, win| {
                    let ok = buf.insert_char(win.cursor_y, win.cursor_x, ch);
                    if ok {
                        win.cursor_x += 1;
                    }
                    ok
                });
                self.finish_edit(checkpoint, ok);
                if !ok {
                    self.set_status("insert failed");
                }
            }
            Key::Ctrl(_) => {}
        }
    }

    fn handle_visual_key(&mut self, key: Key) {
        if let Some(around) = self.pending_visual_textobj_around.take() {
            match key {
                Key::Char(ch) if matches!(ch, 'w' | 'p' | '"' | '`' | ')' | ']' | '}') => {
                    let ok = self.visual_select_text_object_key(ch, around);
                    self.set_status(if ok {
                        if around {
                            format!("va{ch}")
                        } else {
                            format!("vi{ch}")
                        }
                    } else {
                        "text object not found".to_string()
                    });
                }
                _ => {
                    self.set_status(
                        "unsupported text object (implemented: iw/aw, ip/ap, i\"/a\", i`/a`, i)/a), i]/a], i}/a})",
                    );
                }
            }
            return;
        }

        match key {
            Key::Esc | Key::Ctrl('c') => {
                self.pending_visual_textobj_around = None;
                self.mode = Mode::Normal;
                self.set_status("normal");
            }
            Key::Char('h') | Key::Left => self.move_left(),
            Key::Char('j') | Key::Down => self.move_down(),
            Key::Char('k') | Key::Up => self.move_up(),
            Key::Char('l') | Key::Right => self.move_right(),
            Key::Char('0') => self.move_line_start(),
            Key::Char('$') => self.move_line_end(),
            Key::Char('^') => self.move_first_nonblank(),
            Key::Char('w') => self.move_word_forward(),
            Key::Char('b') => self.move_word_backward(),
            Key::Char('e') => self.move_word_end(),
            Key::Char('v') => {
                if let Mode::Visual(state) = &self.mode {
                    match state.kind {
                        VisualKind::Char => {
                            self.mode = Mode::Normal;
                            self.set_status("normal");
                        }
                        VisualKind::Line => {
                            self.mode = Mode::Visual(VisualState {
                                kind: VisualKind::Char,
                                anchor_x: self.current_window.cursor_x,
                                anchor_y: self.current_window.cursor_y,
                            });
                            self.set_status("-- VISUAL --");
                        }
                    }
                }
            }
            Key::Char('V') => {
                let anchor_y = match &self.mode {
                    Mode::Visual(state) => state.anchor_y,
                    _ => self.current_window.cursor_y,
                };
                self.mode = Mode::Visual(VisualState {
                    kind: VisualKind::Line,
                    anchor_x: 0,
                    anchor_y,
                });
                self.current_window.cursor_x = 0;
                self.set_status("-- VISUAL LINE --");
            }
            Key::Char('y') => {
                let ok = self.visual_yank();
                self.mode = Mode::Normal;
                self.set_status(if ok { "visual yank" } else { "visual yank not supported yet" });
            }
            Key::Char('d') => {
                let ok = self.visual_delete();
                self.mode = Mode::Normal;
                self.set_status(if ok { "visual delete" } else { "visual delete not supported yet" });
            }
            Key::Char('i') => {
                self.pending_visual_textobj_around = Some(false);
                self.set_status("vi...");
            }
            Key::Char('a') => {
                self.pending_visual_textobj_around = Some(true);
                self.set_status("va...");
            }
            Key::PageUp => {
                for _ in 0..10 {
                    self.move_up();
                }
            }
            Key::PageDown => {
                for _ in 0..10 {
                    self.move_down();
                }
            }
            _ => {}
        }
    }

    fn handle_command_line_key(&mut self, key: Key) {
        let Some((kind, mut input, mut cursor)) = (match self.mode.clone() {
            Mode::CommandLine(state) => Some((state.kind, state.input, state.cursor)),
            _ => None,
        }) else {
            return;
        };

        match key {
            Key::Esc => {
                self.mode = Mode::Normal;
                self.set_status("command-line canceled");
            }
            Key::Ctrl('c') => {
                self.mode = Mode::Normal;
                self.set_status("command-line canceled");
            }
            Key::Enter => {
                self.push_command_history(kind, &input);
                self.mode = Mode::Normal;
                match kind {
                    CommandLineKind::Ex => ex::execute(self, &format!(":{}", input)),
                    CommandLineKind::SearchForward => self.run_search_submit(input, SearchDirection::Forward),
                    CommandLineKind::SearchBackward => {
                        self.run_search_submit(input, SearchDirection::Backward)
                    }
                }
            }
            Key::Backspace => {
                if cursor > 0 {
                    let start = char_idx_to_byte(&input, cursor - 1);
                    let end = char_idx_to_byte(&input, cursor);
                    input.replace_range(start..end, "");
                    cursor -= 1;
                }
                self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
                self.update_command_line_status();
            }
            Key::Left => {
                cursor = cursor.saturating_sub(1);
                self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
                self.update_command_line_status();
            }
            Key::Right => {
                cursor = (cursor + 1).min(input.chars().count());
                self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
                self.update_command_line_status();
            }
            Key::Up | Key::Down => {
                if matches!(key, Key::Up) {
                    self.recall_last_command_history(kind);
                } else {
                    self.mode = Mode::CommandLine(CommandLineState {
                        kind,
                        input: String::new(),
                        cursor: 0,
                    });
                    self.update_command_line_status();
                }
            }
            Key::Tab => {
                if matches!(kind, CommandLineKind::Ex) {
                    if let Some(completed) = ex::complete_ex_input(&input) {
                        let cursor = completed.chars().count();
                        self.mode = Mode::CommandLine(CommandLineState {
                            kind,
                            input: completed,
                            cursor,
                        });
                        self.update_command_line_status();
                    } else {
                        self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
                        self.set_status("no completion");
                    }
                } else {
                    self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
                    self.set_status("completion not implemented");
                }
            }
            Key::Char(ch) => {
                let byte = char_idx_to_byte(&input, cursor);
                input.insert(byte, ch);
                cursor += 1;
                self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
                self.update_command_line_status();
            }
            Key::PageUp | Key::PageDown | Key::Ctrl(_) => {
                self.mode = Mode::CommandLine(CommandLineState { kind, input, cursor });
            }
        }
    }

    fn update_command_line_status(&mut self) {
        if let Mode::CommandLine(state) = &self.mode {
            let prefix = match state.kind {
                CommandLineKind::Ex => ':',
                CommandLineKind::SearchForward => '/',
                CommandLineKind::SearchBackward => '?',
            };
            self.status = format!("{prefix}{}", state.input);
        }
    }

    fn push_command_history(&mut self, kind: CommandLineKind, input: &str) {
        let text = input.trim();
        if text.is_empty() {
            return;
        }
        let history = match kind {
            CommandLineKind::Ex => &mut self.ex_history,
            CommandLineKind::SearchForward | CommandLineKind::SearchBackward => &mut self.search_history,
        };
        if history.last().map(|s| s.as_str()) != Some(text) {
            history.push(text.to_string());
            if history.len() > 200 {
                history.remove(0);
            }
        }
    }

    fn recall_last_command_history(&mut self, kind: CommandLineKind) {
        let item = match kind {
            CommandLineKind::Ex => self.ex_history.last().cloned(),
            CommandLineKind::SearchForward | CommandLineKind::SearchBackward => {
                self.search_history.last().cloned()
            }
        };
        if let Some(item) = item {
            self.mode = Mode::CommandLine(CommandLineState {
                kind,
                cursor: item.chars().count(),
                input: item,
            });
            self.update_command_line_status();
        } else {
            self.mode = Mode::CommandLine(CommandLineState {
                kind,
                cursor: 0,
                input: String::new(),
            });
            self.set_status("command history empty");
        }
    }

    fn repeat_focus_dir(&mut self, count: usize, mut f: impl FnMut(&mut Editor) -> bool) {
        let mut ok = false;
        for _ in 0..count {
            ok = f(self);
        }
        if ok {
            self.set_status(format!(
                "window {}/{}",
                self.current_window_index + 1,
                self.window_count()
            ));
        } else {
            self.set_status("no window in that direction");
        }
    }

    fn set_last_change_keys(&mut self, keys: Vec<Key>) {
        self.last_change_keys = Some(keys);
    }

    fn should_record_macro_key(&self, key: &Key) -> bool {
        if self.recording_macro_reg.is_none() || self.suppress_macro_recording {
            return false;
        }
        match self.mode {
            Mode::Normal => {
                if matches!(
                    self.pending_normal,
                    PendingNormal::MacroRecordReg | PendingNormal::MacroPlayReg
                ) {
                    return false;
                }
                !matches!(key, Key::Char('q') | Key::Char('@'))
            }
            _ => true,
        }
    }

    fn record_current_macro_key(&mut self, key: Key) {
        if self.recording_macro_reg.is_some() {
            self.recording_macro_buf.push(key);
            if self.recording_macro_buf.len() > 10_000 {
                self.recording_macro_buf.truncate(10_000);
            }
        }
    }

    fn start_macro_recording(&mut self, reg: char) {
        let append = reg.is_ascii_uppercase();
        let reg = reg.to_ascii_lowercase();
        self.recording_macro_reg = Some(reg);
        self.recording_macro_append = append;
        self.recording_macro_buf.clear();
        self.set_status(format!("recording @{reg}"));
    }

    fn stop_macro_recording(&mut self) -> bool {
        let Some(reg) = self.recording_macro_reg.take() else {
            return false;
        };
        let buf = std::mem::take(&mut self.recording_macro_buf);
        let final_buf = if self.recording_macro_append {
            let mut existing = self.named_macros.get(&reg).cloned().unwrap_or_default();
            existing.extend(buf);
            existing
        } else {
            buf
        };
        let reg_data = YankBuffer {
            text: self.serialize_macro_keys(&final_buf),
            linewise: false,
        };
        self.named_macros.insert(reg, final_buf);
        self.named_registers.insert(reg, reg_data);
        self.recording_macro_append = false;
        self.set_status(format!("recorded @{reg}"));
        true
    }

    fn play_macro(&mut self, reg: char, times: usize) -> bool {
        let reg = reg.to_ascii_lowercase();
        let keys = if let Some(keys) = self.named_macros.get(&reg).cloned() {
            keys
        } else if let Some(keys) = self.macro_keys_from_named_register(reg) {
            keys
        } else {
            self.set_status(format!("macro not set: {reg}"));
            return false;
        };
        if self.macro_replay_depth >= 20 {
            self.set_status("macro recursion too deep");
            return false;
        }
        self.last_played_macro_reg = Some(reg);
        self.macro_replay_depth += 1;
        let prev_suppress = self.suppress_macro_recording;
        self.suppress_macro_recording = true;
        for _ in 0..times.max(1) {
            self.feed_keys(&keys);
            if self.should_quit {
                break;
            }
        }
        self.suppress_macro_recording = prev_suppress;
        self.macro_replay_depth = self.macro_replay_depth.saturating_sub(1);
        self.set_status(format!("macro @{reg}"));
        true
    }

    fn serialize_macro_keys(&self, keys: &[Key]) -> String {
        let mut out = String::new();
        for key in keys {
            match key {
                Key::Char('<') => out.push_str("<lt>"),
                Key::Char(ch) => out.push(*ch),
                Key::Ctrl(ch) => out.push_str(&format!("<C-{ch}>")),
                Key::Esc => out.push_str("<Esc>"),
                Key::Enter => out.push_str("<CR>"),
                Key::Backspace => out.push_str("<BS>"),
                Key::Left => out.push_str("<Left>"),
                Key::Right => out.push_str("<Right>"),
                Key::Up => out.push_str("<Up>"),
                Key::Down => out.push_str("<Down>"),
                Key::PageUp => out.push_str("<PageUp>"),
                Key::PageDown => out.push_str("<PageDown>"),
                Key::Tab => out.push_str("<Tab>"),
            }
        }
        out
    }

    fn macro_keys_from_named_register(&self, reg: char) -> Option<Vec<Key>> {
        let data = self.named_registers.get(&reg)?;
        if data.text.is_empty() {
            return Some(Vec::new());
        }
        // Prefer parsing angle-token notation used by recorded macros.
        let parsed = crate::keys::parse_key_stream(&data.text);
        if parsed.len() > 1 || parsed.first() != Some(&Key::Char('<')) || data.text == "<lt>" {
            return Some(parsed);
        }

        // Fallback for plain yanked text/newlines used as a register macro source.
        let mut out = Vec::new();
        for ch in data.text.chars() {
            if ch == '\n' {
                out.push(Key::Enter);
            } else {
                out.push(Key::Char(ch));
            }
        }
        if data.linewise {
            out.push(Key::Enter);
        }
        Some(out)
    }

    fn take_pending_register(&mut self) -> Option<char> {
        self.pending_register.take()
    }

    fn read_register_for_paste(&mut self) -> YankBuffer {
        let reg = self.take_pending_register();
        self.get_register_contents(reg)
    }

    fn get_register_contents(&self, reg: Option<char>) -> YankBuffer {
        match reg {
            None | Some('"') => self.yank.clone(),
            Some('_') => YankBuffer::default(),
            Some(ch @ 'a'..='z') => self
                .named_registers
                .get(&ch)
                .cloned()
                .unwrap_or_default(),
            Some(ch @ 'A'..='Z') => self
                .named_registers
                .get(&ch.to_ascii_lowercase())
                .cloned()
                .unwrap_or_default(),
            Some('0') => self.yank_register_0.clone(),
            Some(ch @ '1'..='9') => self
                .numbered_registers
                .get((ch as u8 - b'1') as usize)
                .cloned()
                .unwrap_or_default(),
            Some('+') | Some('*') => self.yank.clone(),
            _ => self.yank.clone(),
        }
    }

    fn store_yank_result(&mut self, text: String, linewise: bool) {
        let data = YankBuffer { text, linewise };
        let reg = self.take_pending_register();
        self.write_registers_yank(reg, &data);
        if reg != Some('_') {
            self.yank = data;
        }
    }

    fn store_delete_result(&mut self, text: String, linewise: bool) {
        let data = YankBuffer { text, linewise };
        let reg = self.take_pending_register();
        self.write_registers_delete(reg, &data);
        if reg != Some('_') {
            self.yank = data;
        }
    }

    fn write_registers_yank(&mut self, reg: Option<char>, data: &YankBuffer) {
        if reg == Some('_') {
            return;
        }
        if let Some(ch) = reg {
            self.write_explicit_register(ch, data);
        }
        self.yank_register_0 = data.clone();
    }

    fn write_registers_delete(&mut self, reg: Option<char>, data: &YankBuffer) {
        if reg == Some('_') {
            return;
        }
        if let Some(ch) = reg {
            self.write_explicit_register(ch, data);
        }
        // Rotate numbered delete registers: 1 gets newest.
        if self.numbered_registers.len() < 9 {
            self.numbered_registers.resize_with(9, YankBuffer::default);
        }
        for i in (1..self.numbered_registers.len()).rev() {
            self.numbered_registers[i] = self.numbered_registers[i - 1].clone();
        }
        self.numbered_registers[0] = data.clone();
    }

    fn write_explicit_register(&mut self, ch: char, data: &YankBuffer) {
        match ch {
            '"' => {}
            '_' => {}
            '+' | '*' => {
                // Clipboard backend is not implemented; keep unnamed only.
            }
            '0' => {
                self.yank_register_0 = data.clone();
            }
            '1'..='9' => {
                let idx = (ch as u8 - b'1') as usize;
                if idx < self.numbered_registers.len() {
                    self.numbered_registers[idx] = data.clone();
                }
            }
            'a'..='z' => {
                self.named_registers.insert(ch, data.clone());
            }
            'A'..='Z' => {
                let key = ch.to_ascii_lowercase();
                let entry = self.named_registers.entry(key).or_default();
                if entry.text.is_empty() {
                    *entry = data.clone();
                } else if entry.linewise || data.linewise {
                    if !entry.text.is_empty() && !data.text.is_empty() {
                        entry.text.push('\n');
                    }
                    entry.text.push_str(&data.text);
                    entry.linewise = true;
                } else {
                    entry.text.push_str(&data.text);
                    entry.linewise = false;
                }
            }
            _ => {}
        }
    }

    fn keys_with_count_prefix(count: usize, tail: impl IntoIterator<Item = Key>) -> Vec<Key> {
        let mut out = Vec::new();
        if count > 1 {
            for ch in count.to_string().chars() {
                out.push(Key::Char(ch));
            }
        }
        out.extend(tail);
        out
    }

    fn repeat_last_change(&mut self, times: usize) {
        let Some(keys) = self.last_change_keys.clone() else {
            self.set_status("no previous change");
            return;
        };
        for _ in 0..times.max(1) {
            self.feed_keys(&keys);
            if self.should_quit {
                break;
            }
        }
        self.set_status("repeat");
    }

    fn handle_normal_enter(&mut self) {
        let name = self.current_buffer().display_name();
        if name == SCRATCH_QUICKFIX {
            let line = self.current_window.cursor_y;
            if line == 0 {
                self.set_status(format!(
                    "quickfix {}/{}",
                    self.quickfix_current_index_1based().unwrap_or(0),
                    self.quickfix_len()
                ));
                return;
            }
            let idx = line - 1;
            if idx < self.quickfix_list.len() {
                self.quickfix_index = Some(idx);
                if self.quickfix_jump_current() {
                    self.set_status(format!(
                        "qf {}/{} {}",
                        self.quickfix_current_index_1based().unwrap_or(0),
                        self.quickfix_len(),
                        self.current_buffer().display_name()
                    ));
                } else {
                    self.set_status("quickfix jump failed");
                }
            }
            return;
        }
        if name == SCRATCH_LOCATION {
            let line = self.current_window.cursor_y;
            if line == 0 {
                self.set_status(format!(
                    "loc {}/{}",
                    self.location_current_index_1based().unwrap_or(0),
                    self.location_len()
                ));
                return;
            }
            let idx = line - 1;
            if idx < self.location_list.len() {
                self.location_index = Some(idx);
                if self.location_jump_current() {
                    self.set_status(format!(
                        "loc {}/{} {}",
                        self.location_current_index_1based().unwrap_or(0),
                        self.location_len(),
                        self.current_buffer().display_name()
                    ));
                } else {
                    self.set_status("location jump failed");
                }
            }
            return;
        }
        if name == SCRATCH_TABS {
            let line = self.current_window.cursor_y;
            if line == 0 {
                self.set_status(format!("tab {}/{}", self.current_tab_number(), self.tab_count()));
                return;
            }
            let idx1 = line;
            if self.goto_tab_number_1based(idx1) {
                self.set_status(format!("tab {}/{}", self.current_tab_number(), self.tab_count()));
            } else {
                self.set_status("tab jump failed");
            }
            return;
        }
        if name == SCRATCH_BUFFERS {
            let line = self.current_window.cursor_y;
            if line == 0 {
                self.set_status(format!("buffers {}", self.buffer_count()));
                return;
            }
            let idx1 = line;
            if self.switch_buffer_by_index_1based(idx1) {
                self.set_status(format!("buffer {}", self.current_buffer().display_name()));
            } else {
                self.set_status("buffer jump failed");
            }
        }
    }

    fn push_count_digit(&mut self, ch: char) {
        let digit = ch.to_digit(10).unwrap_or(0) as usize;
        let current = self.pending_count.unwrap_or(0);
        let next = current.saturating_mul(10).saturating_add(digit).max(1);
        self.pending_count = Some(next);
        self.set_status(next.to_string());
    }

    fn take_count_or_one(&mut self) -> usize {
        self.pending_count.take().unwrap_or(1).max(1)
    }

    fn clear_count(&mut self) {
        self.pending_count = None;
    }

    fn run_search_submit(&mut self, pattern: String, direction: SearchDirection) {
        if pattern.is_empty() {
            self.set_status("empty search pattern");
            return;
        }
        let found = self.search_pattern(pattern.clone(), direction);
        self.last_search = Some(SearchState { pattern, direction });
        if !found {
            self.set_status("pattern not found");
        }
    }

    fn repeat_search(&mut self, reverse: bool) {
        let Some(last) = self.last_search.clone() else {
            self.set_status("no previous search");
            return;
        };
        let dir = if reverse {
            match last.direction {
                SearchDirection::Forward => SearchDirection::Backward,
                SearchDirection::Backward => SearchDirection::Forward,
            }
        } else {
            last.direction
        };
        if !self.search_pattern(last.pattern, dir) {
            self.set_status("pattern not found");
        }
    }

    fn repeat_find_char(&mut self, reverse: bool, count: usize) {
        let Some(last) = self.last_find else {
            self.set_status("no previous find");
            return;
        };
        let direction = if reverse {
            match last.direction {
                FindDirection::Forward => FindDirection::Backward,
                FindDirection::Backward => FindDirection::Forward,
            }
        } else {
            last.direction
        };
        if !self.find_char_motion(last.target, direction, last.till, count.max(1)) {
            self.set_status("char not found");
        }
    }

    fn find_char_motion(
        &mut self,
        target: char,
        direction: FindDirection,
        till: bool,
        count: usize,
    ) -> bool {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let Some(line) = self.current_buffer().line(y) else {
            return false;
        };
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return false;
        }

        let mut found: Option<usize> = None;
        let mut seen = 0usize;
        match direction {
            FindDirection::Forward => {
                let mut i = x.saturating_add(1);
                while i < chars.len() {
                    if chars[i] == target {
                        seen += 1;
                        if seen == count {
                            found = Some(i);
                            break;
                        }
                    }
                    i += 1;
                }
            }
            FindDirection::Backward => {
                if x == 0 {
                    return false;
                }
                let mut i = x - 1;
                loop {
                    if chars[i] == target {
                        seen += 1;
                        if seen == count {
                            found = Some(i);
                            break;
                        }
                    }
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                }
            }
        }
        let Some(found_x) = found else {
            return false;
        };
        self.current_window.cursor_x = match (direction, till) {
            (FindDirection::Forward, false) => found_x,
            (FindDirection::Forward, true) => found_x.saturating_sub(1),
            (FindDirection::Backward, false) => found_x,
            (FindDirection::Backward, true) => (found_x + 1).min(chars.len()),
        };
        self.set_status(format!(
            "{}{}{}",
            match direction {
                FindDirection::Forward => if till { "t" } else { "f" },
                FindDirection::Backward => if till { "T" } else { "F" },
            },
            target,
            if count > 1 { format!(" ({count})") } else { String::new() }
        ));
        true
    }

    fn search_word_under_cursor(&mut self, direction: SearchDirection) {
        let Some(word) = self.word_under_cursor() else {
            self.set_status("no word under cursor");
            return;
        };
        self.run_search_submit(word, direction);
    }

    fn delete_text_object_key(&mut self, key: char, around: bool) -> bool {
        if key == 'p' {
            let Some((sy, ey)) = self.paragraph_text_object_line_range(around) else {
                return false;
            };
            let checkpoint = self.push_undo_snapshot();
            let (ok, removed_lines) = self.with_current_mut(|buf, win| {
                if sy >= buf.line_count() || ey >= buf.line_count() || sy > ey {
                    return (false, Vec::new());
                }
                let mut removed = Vec::new();
                for _ in sy..=ey {
                    if let Some(line) = buf.delete_line(sy) {
                        removed.push(line);
                    } else {
                        break;
                    }
                }
                let ok = !removed.is_empty();
                if ok {
                    win.cursor_y = sy.min(buf.line_count().saturating_sub(1));
                    win.cursor_x = 0;
                }
                (ok, removed)
            });
            if ok {
                self.store_delete_result(removed_lines.join("\n"), true);
            }
            self.finish_edit(checkpoint, ok);
            return ok;
        }
        let Some((y, sx, ex)) = self.text_object_range(key, around) else {
            return false;
        };
        let checkpoint = self.push_undo_snapshot();
        let (ok, removed) = self.with_current_mut(|buf, win| {
            let removed = delete_range_single_line(buf, y, sx, y, ex);
            if removed.is_some() {
                win.cursor_y = y;
                win.cursor_x = sx;
                (true, removed)
            } else {
                (false, None)
            }
        });
        if let Some(text) = removed {
            self.store_delete_result(text, false);
        }
        self.finish_edit(checkpoint, ok);
        ok
    }

    fn yank_text_object_key(&mut self, key: char, around: bool) -> bool {
        if key == 'p' {
            let Some((sy, ey)) = self.paragraph_text_object_line_range(around) else {
                return false;
            };
            let mut lines = Vec::new();
            for y in sy..=ey {
                let Some(line) = self.current_buffer().line(y) else {
                    return false;
                };
                lines.push(line.to_string());
            }
            self.store_yank_result(lines.join("\n"), true);
            return true;
        }
        let Some((y, sx, ex)) = self.text_object_range(key, around) else {
            return false;
        };
        let Some(line) = self.current_buffer().line(y) else {
            return false;
        };
        let bs = char_idx_to_byte(line, sx);
        let be = char_idx_to_byte(line, ex);
        if bs >= be {
            return false;
        }
        self.store_yank_result(line[bs..be].to_string(), false);
        true
    }

    fn text_object_range(&self, key: char, around: bool) -> Option<(usize, usize, usize)> {
        match key {
            'w' => self.word_text_object_range(around),
            'p' => None,
            '"' | '`' => self.quote_text_object_range(key, around),
            ')' => self.paired_text_object_range('(', ')', around),
            ']' => self.paired_text_object_range('[', ']', around),
            '}' => self.paired_text_object_range('{', '}', around),
            _ => None,
        }
    }

    fn word_text_object_range(&self, around: bool) -> Option<(usize, usize, usize)> {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let line = self.current_buffer().line(y)?;
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return None;
        }

        let mut pivot = None;
        if x < chars.len() && is_word_char(chars[x]) {
            pivot = Some(x);
        } else {
            for (i, ch) in chars.iter().enumerate().skip(x.min(chars.len())) {
                if is_word_char(*ch) {
                    pivot = Some(i);
                    break;
                }
            }
            if pivot.is_none() {
                let start = x.min(chars.len().saturating_sub(1));
                for i in (0..=start).rev() {
                    if is_word_char(chars[i]) {
                        pivot = Some(i);
                        break;
                    }
                }
            }
        }
        let pivot = pivot?;

        let mut sx = pivot;
        let mut ex = pivot + 1;
        while sx > 0 && is_word_char(chars[sx - 1]) {
            sx -= 1;
        }
        while ex < chars.len() && is_word_char(chars[ex]) {
            ex += 1;
        }
        if around {
            let mut ex2 = ex;
            while ex2 < chars.len() && chars[ex2].is_whitespace() {
                ex2 += 1;
            }
            if ex2 > ex {
                ex = ex2;
            } else {
                while sx > 0 && chars[sx - 1].is_whitespace() {
                    sx -= 1;
                }
            }
        }
        Some((y, sx, ex))
    }

    fn quote_text_object_range(&self, delim: char, around: bool) -> Option<(usize, usize, usize)> {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let line = self.current_buffer().line(y)?;
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return None;
        }
        let start = x.min(chars.len().saturating_sub(1));
        let mut left = None;
        for i in (0..=start).rev() {
            if chars[i] == delim {
                left = Some(i);
                break;
            }
        }
        let left = left?;
        let mut right = None;
        for (i, ch) in chars.iter().enumerate().skip(left + 1) {
            if *ch == delim {
                right = Some(i);
                break;
            }
        }
        let right = right?;
        if around {
            Some((y, left, right + 1))
        } else if left + 1 <= right {
            Some((y, left + 1, right))
        } else {
            None
        }
    }

    fn paired_text_object_range(
        &self,
        open_ch: char,
        close_ch: char,
        around: bool,
    ) -> Option<(usize, usize, usize)> {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let line = self.current_buffer().line(y)?;
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return None;
        }
        let start = x.min(chars.len().saturating_sub(1));

        let mut depth = 0usize;
        let mut left = None;
        for i in (0..=start).rev() {
            let c = chars[i];
            if c == close_ch {
                depth += 1;
            } else if c == open_ch {
                if depth == 0 {
                    left = Some(i);
                    break;
                }
                depth -= 1;
            }
        }
        let left = left?;

        depth = 0;
        let mut right = None;
        for (i, c) in chars.iter().enumerate().skip(left + 1) {
            if *c == open_ch {
                depth += 1;
            } else if *c == close_ch {
                if depth == 0 {
                    right = Some(i);
                    break;
                }
                depth -= 1;
            }
        }
        let right = right?;
        if around {
            Some((y, left, right + 1))
        } else if left + 1 <= right {
            Some((y, left + 1, right))
        } else {
            None
        }
    }

    fn paragraph_text_object_line_range(&self, around: bool) -> Option<(usize, usize)> {
        let buf = self.current_buffer();
        if buf.line_count() == 0 {
            return None;
        }
        let y = self.current_window.cursor_y.min(buf.line_count().saturating_sub(1));
        let current_blank = buf.line(y).map(is_blank_line).unwrap_or(true);

        let mut sy = y;
        let mut ey = y;
        if current_blank {
            while sy > 0 && buf.line(sy - 1).map(is_blank_line).unwrap_or(false) {
                sy -= 1;
            }
            while ey + 1 < buf.line_count() && buf.line(ey + 1).map(is_blank_line).unwrap_or(false) {
                ey += 1;
            }
            return Some((sy, ey));
        }

        while sy > 0 && !buf.line(sy - 1).map(is_blank_line).unwrap_or(true) {
            sy -= 1;
        }
        while ey + 1 < buf.line_count() && !buf.line(ey + 1).map(is_blank_line).unwrap_or(true) {
            ey += 1;
        }
        if around {
            while sy > 0 && buf.line(sy - 1).map(is_blank_line).unwrap_or(false) {
                sy -= 1;
            }
            while ey + 1 < buf.line_count() && buf.line(ey + 1).map(is_blank_line).unwrap_or(false) {
                ey += 1;
            }
        }
        Some((sy, ey))
    }

    fn visual_select_text_object_key(&mut self, key: char, around: bool) -> bool {
        if key == 'p' {
            let Some((sy, ey)) = self.paragraph_text_object_line_range(around) else {
                return false;
            };
            self.mode = Mode::Visual(VisualState {
                kind: VisualKind::Line,
                anchor_x: 0,
                anchor_y: sy,
            });
            self.current_window.cursor_y = ey;
            self.current_window.cursor_x = 0;
            return true;
        }
        let Some((y, sx, ex)) = self.text_object_range(key, around) else {
            return false;
        };
        if ex == 0 {
            return false;
        }
        self.mode = Mode::Visual(VisualState {
            kind: VisualKind::Char,
            anchor_x: sx,
            anchor_y: y,
        });
        self.current_window.cursor_y = y;
        self.current_window.cursor_x = ex - 1;
        true
    }

    fn set_mark(&mut self, name: char) {
        self.marks.insert(
            name,
            JumpPos {
                buffer_id: self.current_window.buffer_id,
                line: self.current_window.cursor_y,
                col: self.current_window.cursor_x,
            },
        );
    }

    fn jump_to_mark(&mut self, name: char, linewise: bool) {
        let Some(pos) = self.marks.get(&name).copied() else {
            self.set_status(format!("mark not set: {name}"));
            return;
        };
        self.push_jump_current();
        let col = if linewise { 0 } else { pos.col };
        if self.jump_to_buffer_position(pos.buffer_id, pos.line, col) {
            self.set_status(format!("mark {name}"));
        } else {
            self.set_status("mark jump failed");
        }
    }

    fn push_jump_current(&mut self) {
        let pos = JumpPos {
            buffer_id: self.current_window.buffer_id,
            line: self.current_window.cursor_y,
            col: self.current_window.cursor_x,
        };
        if self.jumplist.last().copied() == Some(pos) {
            self.jumplist_index = Some(self.jumplist.len().saturating_sub(1));
            return;
        }
        if let Some(idx) = self.jumplist_index {
            if idx + 1 < self.jumplist.len() {
                self.jumplist.truncate(idx + 1);
            }
        }
        self.jumplist.push(pos);
        if self.jumplist.len() > 200 {
            self.jumplist.remove(0);
        }
        self.jumplist_index = Some(self.jumplist.len().saturating_sub(1));
    }

    fn jumplist_back(&mut self, linewise: bool) {
        let Some(idx) = self.jumplist_index else {
            self.set_status("jumplist empty");
            return;
        };
        if idx == 0 {
            self.set_status("older position not found");
            return;
        }
        let next = idx - 1;
        self.jumplist_index = Some(next);
        let pos = self.jumplist[next];
        let col = if linewise { 0 } else { pos.col };
        if self.jump_to_buffer_position(pos.buffer_id, pos.line, col) {
            self.set_status(format!("jump {}/{}", next + 1, self.jumplist.len()));
        } else {
            self.set_status("jump failed");
        }
    }

    fn jumplist_forward(&mut self, linewise: bool) {
        let Some(idx) = self.jumplist_index else {
            self.set_status("jumplist empty");
            return;
        };
        if idx + 1 >= self.jumplist.len() {
            self.set_status("newer position not found");
            return;
        }
        let next = idx + 1;
        self.jumplist_index = Some(next);
        let pos = self.jumplist[next];
        let col = if linewise { 0 } else { pos.col };
        if self.jump_to_buffer_position(pos.buffer_id, pos.line, col) {
            self.set_status(format!("jump {}/{}", next + 1, self.jumplist.len()));
        } else {
            self.set_status("jump failed");
        }
    }

    fn open_file_under_cursor(&mut self) {
        let Some(token) = self.file_token_under_cursor() else {
            self.set_status("gf: no file under cursor");
            return;
        };
        let path = self.resolve_path_like_token(&token);
        self.push_jump_current();
        match self.open_in_new_buffer(path.clone()) {
            Ok(_) => self.set_status(format!("gf: {}", path.display())),
            Err(err) => self.set_status(format!("gf error: {err}")),
        }
    }

    fn search_pattern(&mut self, pattern: String, direction: SearchDirection) -> bool {
        let (start_y, start_x) = (self.current_window.cursor_y, self.current_window.cursor_x);
        let ignore_case = self.search_ignore_case_for(&pattern);
        let found = match direction {
            SearchDirection::Forward => self.find_forward(&pattern, start_y, start_x, ignore_case),
            SearchDirection::Backward => self.find_backward(&pattern, start_y, start_x, ignore_case),
        }
        .or_else(|| match direction {
            SearchDirection::Forward => self.find_forward_inclusive(&pattern, 0, 0, ignore_case),
            SearchDirection::Backward => {
                let last_y = self.current_buffer().line_count().saturating_sub(1);
                let last_x = self.current_buffer().line_len_chars(last_y);
                self.find_backward(&pattern, last_y, last_x, ignore_case)
            }
        });

        if let Some((y, x)) = found {
            self.push_jump_current();
            self.set_cursor(y, x);
            let mark = match direction {
                SearchDirection::Forward => '/',
                SearchDirection::Backward => '?',
            };
            self.set_status(format!("{mark}{}", pattern));
            true
        } else {
            false
        }
    }

    fn search_ignore_case_for(&self, pattern: &str) -> bool {
        if !self.ignorecase {
            return false;
        }
        if self.smartcase && pattern.chars().any(|c| c.is_ascii_uppercase()) {
            return false;
        }
        true
    }

    fn visual_selection_range(&self) -> Option<VisualSelection> {
        let Mode::Visual(state) = &self.mode else {
            return None;
        };
        let (cy, cx) = (self.current_window.cursor_y, self.current_window.cursor_x);
        match state.kind {
            VisualKind::Char => {
                if state.anchor_y != cy {
                    return None;
                }
                let (sx, ex_inclusive) = if state.anchor_x <= cx {
                    (state.anchor_x, cx)
                } else {
                    (cx, state.anchor_x)
                };
                Some(VisualSelection::CharSingleLine {
                    y: cy,
                    sx,
                    ex_exclusive: ex_inclusive + 1,
                })
            }
            VisualKind::Line => {
                let (sy, ey) = if state.anchor_y <= cy {
                    (state.anchor_y, cy)
                } else {
                    (cy, state.anchor_y)
                };
                Some(VisualSelection::LineRange { sy, ey })
            }
        }
    }

    fn visual_yank(&mut self) -> bool {
        match self.visual_selection_range() {
            Some(VisualSelection::CharSingleLine {
                y,
                sx,
                ex_exclusive,
            }) => {
                let Some(line) = self.current_buffer().line(y) else {
                    return false;
                };
                let bs = char_idx_to_byte(line, sx);
                let be = char_idx_to_byte(line, ex_exclusive);
                if bs >= be {
                    return false;
                }
                self.store_yank_result(line[bs..be].to_string(), false);
                true
            }
            Some(VisualSelection::LineRange { sy, ey }) => {
                let mut lines = Vec::new();
                for y in sy..=ey {
                    let Some(line) = self.current_buffer().line(y) else {
                        return false;
                    };
                    lines.push(line.to_string());
                }
                self.store_yank_result(lines.join("\n"), true);
                true
            }
            None => false,
        }
    }

    fn visual_delete(&mut self) -> bool {
        match self.visual_selection_range() {
            Some(VisualSelection::CharSingleLine {
                y,
                sx,
                ex_exclusive,
            }) => {
                let checkpoint = self.push_undo_snapshot();
                let (ok, removed) = self.with_current_mut(|buf, win| {
                    let removed = delete_range_single_line(buf, y, sx, y, ex_exclusive);
                    if removed.is_some() {
                        win.cursor_y = y;
                        win.cursor_x = sx;
                        (true, removed)
                    } else {
                        (false, None)
                    }
                });
                if let Some(text) = removed {
                    self.store_delete_result(text, false);
                }
                self.finish_edit(checkpoint, ok);
                ok
            }
            Some(VisualSelection::LineRange { sy, ey }) => {
                let checkpoint = self.push_undo_snapshot();
                let (ok, removed_lines) = self.with_current_mut(|buf, win| {
                    if sy >= buf.line_count() || ey >= buf.line_count() || sy > ey {
                        return (false, Vec::new());
                    }
                    let mut removed = Vec::new();
                    for _ in sy..=ey {
                        if let Some(line) = buf.delete_line(sy) {
                            removed.push(line);
                        } else {
                            return (false, removed);
                        }
                    }
                    win.cursor_y = sy.min(buf.line_count().saturating_sub(1));
                    win.cursor_x = 0;
                    (true, removed)
                });
                if ok {
                    self.store_delete_result(removed_lines.join("\n"), true);
                }
                self.finish_edit(checkpoint, ok);
                ok
            }
            None => false,
        }
    }

    fn find_forward(
        &self,
        pattern: &str,
        start_y: usize,
        start_x: usize,
        ignore_case: bool,
    ) -> Option<(usize, usize)> {
        self.find_forward_impl(pattern, start_y, start_x, false, ignore_case)
    }

    fn find_forward_inclusive(
        &self,
        pattern: &str,
        start_y: usize,
        start_x: usize,
        ignore_case: bool,
    ) -> Option<(usize, usize)> {
        self.find_forward_impl(pattern, start_y, start_x, true, ignore_case)
    }

    fn find_forward_impl(
        &self,
        pattern: &str,
        start_y: usize,
        start_x: usize,
        inclusive: bool,
        ignore_case: bool,
    ) -> Option<(usize, usize)> {
        let buf = self.current_buffer();
        if buf.line_count() == 0 {
            return None;
        }
        for y in start_y..buf.line_count() {
            let line = buf.line(y)?;
            let line_len = line.chars().count();
            let x0 = if y == start_y {
                if inclusive {
                    start_x.min(line_len)
                } else if start_x < line_len {
                    start_x + 1
                } else {
                    line_len
                }
            } else {
                0
            };
            let byte0 = char_idx_to_byte(line, x0);
            if let Some(rel) = find_in_slice(&line[byte0..], pattern, ignore_case) {
                let byte_idx = byte0 + rel;
                let char_idx = line[..byte_idx].chars().count();
                return Some((y, char_idx));
            }
        }
        None
    }

    fn find_backward(
        &self,
        pattern: &str,
        start_y: usize,
        start_x: usize,
        ignore_case: bool,
    ) -> Option<(usize, usize)> {
        let buf = self.current_buffer();
        if buf.line_count() == 0 {
            return None;
        }
        let mut y = start_y.min(buf.line_count() - 1);
        loop {
            let line = buf.line(y)?;
            let limit_x = if y == start_y {
                start_x.min(line.chars().count())
            } else {
                line.chars().count()
            };
            let byte_limit = char_idx_to_byte(line, limit_x);
            if let Some(byte_idx) = rfind_in_slice(&line[..byte_limit], pattern, ignore_case) {
                let char_idx = line[..byte_idx].chars().count();
                return Some((y, char_idx));
            }
            if y == 0 {
                break;
            }
            y -= 1;
        }
        None
    }

    fn push_undo_snapshot(&mut self) -> usize {
        let before_len = self.undo_stack.len();
        let buf = self.current_buffer();
        self.undo_stack.push(UndoState {
            lines: buf.lines.clone(),
            cursor_x: self.current_window.cursor_x,
            cursor_y: self.current_window.cursor_y,
        });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        before_len
    }

    fn finish_edit(&mut self, before_len: usize, changed: bool) {
        if changed {
            return;
        }
        if self.undo_stack.len() > before_len {
            self.undo_stack.pop();
        }
    }

    fn undo(&mut self) {
        let Some(state) = self.undo_stack.pop() else {
            self.set_status("nothing to undo");
            return;
        };
        let current = self.current_buffer();
        self.redo_stack.push(UndoState {
            lines: current.lines.clone(),
            cursor_x: self.current_window.cursor_x,
            cursor_y: self.current_window.cursor_y,
        });
        self.with_current_mut(|buf, win| {
            buf.lines = state.lines;
            buf.modified = true;
            win.cursor_x = state.cursor_x;
            win.cursor_y = state.cursor_y;
        });
        self.clamp_cursor();
        self.set_status("undo");
    }

    fn redo(&mut self) {
        let Some(state) = self.redo_stack.pop() else {
            self.set_status("nothing to redo");
            return;
        };
        let current = self.current_buffer();
        self.undo_stack.push(UndoState {
            lines: current.lines.clone(),
            cursor_x: self.current_window.cursor_x,
            cursor_y: self.current_window.cursor_y,
        });
        self.with_current_mut(|buf, win| {
            buf.lines = state.lines;
            buf.modified = true;
            win.cursor_x = state.cursor_x;
            win.cursor_y = state.cursor_y;
        });
        self.clamp_cursor();
        self.set_status("redo");
    }

    fn paste_after(&mut self) -> bool {
        self.paste(true)
    }

    fn paste_before(&mut self) -> bool {
        self.paste(false)
    }

    fn paste(&mut self, after: bool) -> bool {
        let yanked = self.read_register_for_paste();
        if yanked.text.is_empty() {
            self.set_status("yank buffer empty");
            return false;
        }
        let checkpoint = self.push_undo_snapshot();
        let changed = if yanked.linewise {
            let lines: Vec<String> = yanked.text.split('\n').map(ToString::to_string).collect();
            self.with_current_mut(|buf, win| {
                let mut idx = if after { win.cursor_y + 1 } else { win.cursor_y };
                for line in &lines {
                    if !buf.insert_line(idx, line.clone()) {
                        return false;
                    }
                    idx += 1;
                }
                win.cursor_y = if after { idx.saturating_sub(lines.len()) } else { idx };
                win.cursor_x = 0;
                true
            })
        } else {
            self.with_current_mut(|buf, win| {
                let mut x = win.cursor_x;
                if after && x < buf.line_len_chars(win.cursor_y) {
                    x += 1;
                }
                let ok = buf.insert_str(win.cursor_y, x, &yanked.text);
                if ok {
                    win.cursor_x = x + yanked.text.chars().count().saturating_sub(1);
                }
                ok
            })
        };
        self.finish_edit(checkpoint, changed);
        self.set_status(if changed { "paste" } else { "paste failed" });
        changed
    }

    fn delete_word_motion(&mut self, motion: DirectionMotion) -> bool {
        let count = self.take_count_or_one();
        let Some(((sy, sx), (ey, ex))) = self.word_motion_range(motion, count) else {
            return false;
        };
        let checkpoint = self.push_undo_snapshot();
        let (ok, yanked) = self.with_current_mut(|buf, win| {
            let removed = delete_range_single_line(buf, sy, sx, ey, ex);
            if removed.is_some() {
                win.cursor_y = sy;
                win.cursor_x = sx;
                (true, removed)
            } else {
                (false, None)
            }
        });
        if let Some(text) = yanked {
            self.store_delete_result(text, false);
        }
        self.finish_edit(checkpoint, ok);
        ok
    }

    fn yank_word_motion(&mut self, motion: DirectionMotion) -> bool {
        let count = self.take_count_or_one();
        let Some(((sy, sx), (ey, ex))) = self.word_motion_range(motion, count) else {
            return false;
        };
        if sy != ey {
            return false;
        }
        let Some(line) = self.current_buffer().line(sy) else {
            return false;
        };
        let bs = char_idx_to_byte(line, sx);
        let be = char_idx_to_byte(line, ex);
        if bs >= be {
            return false;
        }
        self.store_yank_result(line[bs..be].to_string(), false);
        true
    }

    fn join_lines_below(&mut self, count: usize) -> bool {
        let joins = if count > 1 { count - 1 } else { 1 };
        let checkpoint = self.push_undo_snapshot();
        let cursor_x = self.current_window.cursor_x;
        let (ok, final_x) = self.with_current_mut(|buf, win| {
            if buf.readonly || !buf.modifiable {
                return (false, win.cursor_x);
            }
            let mut any = false;
            for _ in 0..joins {
                let y = win.cursor_y;
                if y + 1 >= buf.lines.len() {
                    break;
                }
                let next = buf.lines.remove(y + 1);
                let cur = &mut buf.lines[y];
                let next_trimmed = next.trim_start();
                let need_space = !cur.is_empty()
                    && !next_trimmed.is_empty()
                    && !cur.chars().last().map(|c| c.is_whitespace()).unwrap_or(false);
                while cur.chars().last().map(|c| c.is_whitespace()).unwrap_or(false) {
                    cur.pop();
                }
                if need_space {
                    cur.push(' ');
                }
                cur.push_str(next_trimmed);
                buf.modified = true;
                any = true;
            }
            if any {
                let max_x = buf.line_len_chars(win.cursor_y);
                win.cursor_x = cursor_x.min(max_x);
            }
            (any, win.cursor_x)
        });
        self.finish_edit(checkpoint, ok);
        if ok {
            self.current_window.cursor_x = final_x;
            self.set_last_change_keys(Self::keys_with_count_prefix(
                count,
                [Key::Char('J')],
            ));
        }
        ok
    }

    fn toggle_case_under_cursor(&mut self, count: usize) -> bool {
        let checkpoint = self.push_undo_snapshot();
        let ok = self.with_current_mut(|buf, win| {
            let mut any = false;
            for _ in 0..count.max(1) {
                let ch = buf
                    .line(win.cursor_y)
                    .and_then(|line| line.chars().nth(win.cursor_x));
                let Some(ch) = ch else { break };
                let repl = if ch.is_ascii_lowercase() {
                    Some(ch.to_ascii_uppercase())
                } else if ch.is_ascii_uppercase() {
                    Some(ch.to_ascii_lowercase())
                } else {
                    None
                };
                if let Some(rep) = repl {
                    if buf.replace_char(win.cursor_y, win.cursor_x, rep) {
                        any = true;
                    }
                }
                let max_x = buf.line_len_chars(win.cursor_y);
                if win.cursor_x + 1 < max_x {
                    win.cursor_x += 1;
                } else {
                    break;
                }
            }
            any
        });
        self.finish_edit(checkpoint, ok);
        if ok {
            self.set_last_change_keys(Self::keys_with_count_prefix(
                count,
                [Key::Char('~')],
            ));
        }
        ok
    }

    fn word_motion_range(
        &self,
        motion: DirectionMotion,
        count: usize,
    ) -> Option<((usize, usize), (usize, usize))> {
        let (cy, cx) = (self.current_window.cursor_y, self.current_window.cursor_x);
        match motion {
            DirectionMotion::Forward => {
                let mut y = cy;
                let mut x = cx;
                let start = (y, x);
                for _ in 0..count.max(1) {
                    let start_is_word = self.char_at(y, x).map(is_word_char).unwrap_or(false);
                    if start_is_word {
                        while let Some(ch) = self.char_at(y, x) {
                            if !is_word_char(ch) {
                                break;
                            }
                            if !self.advance_pos(&mut y, &mut x) {
                                break;
                            }
                        }
                    } else {
                        loop {
                            match self.char_at(y, x) {
                                Some(ch) if !is_word_char(ch) => {
                                    if !self.advance_pos(&mut y, &mut x) {
                                        break;
                                    }
                                }
                                _ => break,
                            }
                        }
                        while let Some(ch) = self.char_at(y, x) {
                            if !is_word_char(ch) {
                                break;
                            }
                            if !self.advance_pos(&mut y, &mut x) {
                                break;
                            }
                        }
                    }
                }
                if start == (y, x) {
                    None
                } else {
                    Some((start, (y, x)))
                }
            }
            DirectionMotion::Backward => {
                if cy == 0 && cx == 0 {
                    return None;
                }
                let end = (cy, cx);
                let mut y = cy;
                let mut x = cx;
                for step in 0..count.max(1) {
                    if step == 0 {
                        let _ = self.retreat_pos(&mut y, &mut x);
                    } else if !self.retreat_pos(&mut y, &mut x) {
                        break;
                    }
                    while let Some(ch) = self.char_at(y, x) {
                        if is_word_char(ch) {
                            break;
                        }
                        if y == 0 && x == 0 {
                            break;
                        }
                        if !self.retreat_pos(&mut y, &mut x) {
                            break;
                        }
                    }
                    while x > 0 || y > 0 {
                        let mut py = y;
                        let mut px = x;
                        if !self.retreat_pos(&mut py, &mut px) {
                            break;
                        }
                        if self.char_at(py, px).map(is_word_char).unwrap_or(false) {
                            y = py;
                            x = px;
                        } else {
                            break;
                        }
                    }
                }
                let start = (y, x);
                if start == end {
                    None
                } else {
                    Some((start, end))
                }
            }
        }
    }

    fn move_word_forward(&mut self) {
        let (mut y, mut x) = (self.current_window.cursor_y, self.current_window.cursor_x);
        let start_on_word = self
            .char_at(y, x)
            .map(is_word_char)
            .unwrap_or(false);

        if start_on_word {
            while let Some(ch) = self.char_at(y, x) {
                if !is_word_char(ch) {
                    break;
                }
                if !self.advance_pos(&mut y, &mut x) {
                    self.set_cursor(y, x);
                    return;
                }
            }
        }
        loop {
            match self.char_at(y, x) {
                Some(ch) if is_word_char(ch) => break,
                Some(_) => {
                    if !self.advance_pos(&mut y, &mut x) {
                        break;
                    }
                }
                None => break,
            }
        }
        self.set_cursor(y, x);
    }

    fn move_word_backward(&mut self) {
        let (mut y, mut x) = (self.current_window.cursor_y, self.current_window.cursor_x);
        if x == 0 && y == 0 {
            return;
        }
        self.retreat_pos(&mut y, &mut x);
        while let Some(ch) = self.char_at(y, x) {
            if is_word_char(ch) {
                break;
            }
            if y == 0 && x == 0 {
                self.set_cursor(y, x);
                return;
            }
            if !self.retreat_pos(&mut y, &mut x) {
                break;
            }
        }
        while x > 0 {
            let mut py = y;
            let mut px = x;
            if !self.retreat_pos(&mut py, &mut px) {
                break;
            }
            if self.char_at(py, px).map(is_word_char).unwrap_or(false) {
                y = py;
                x = px;
            } else {
                break;
            }
        }
        self.set_cursor(y, x);
    }

    fn move_word_end(&mut self) {
        let (mut y, mut x) = (self.current_window.cursor_y, self.current_window.cursor_x);

        if !self.char_at(y, x).map(is_word_char).unwrap_or(false) {
            loop {
                match self.char_at(y, x) {
                    Some(ch) if is_word_char(ch) => break,
                    Some(_) => {
                        if !self.advance_pos(&mut y, &mut x) {
                            self.set_cursor(y, x);
                            return;
                        }
                    }
                    None => {
                        self.set_cursor(y, x);
                        return;
                    }
                }
            }
        }

        loop {
            let mut ny = y;
            let mut nx = x;
            if !self.advance_pos(&mut ny, &mut nx) {
                break;
            }
            if self.char_at(ny, nx).map(is_word_char).unwrap_or(false) {
                y = ny;
                x = nx;
            } else {
                break;
            }
        }
        self.set_cursor(y, x);
    }

    fn jump_matching_bracket(&mut self) -> bool {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let Some(ch) = self.char_at(y, x) else {
            return false;
        };
        let (mate_open, mate_close, dir) = match ch {
            '(' => ('(', ')', FindDirection::Forward),
            '[' => ('[', ']', FindDirection::Forward),
            '{' => ('{', '}', FindDirection::Forward),
            ')' => ('(', ')', FindDirection::Backward),
            ']' => ('[', ']', FindDirection::Backward),
            '}' => ('{', '}', FindDirection::Backward),
            _ => return false,
        };

        let mut cy = y;
        let mut cx = x;
        let mut depth = 0usize;
        let step_ok = match dir {
            FindDirection::Forward => self.advance_pos(&mut cy, &mut cx),
            FindDirection::Backward => self.retreat_pos(&mut cy, &mut cx),
        };
        if !step_ok {
            return false;
        }
        loop {
            let Some(c) = self.char_at(cy, cx) else {
                return false;
            };
            match dir {
                FindDirection::Forward => {
                    if c == mate_open {
                        depth += 1;
                    } else if c == mate_close {
                        if depth == 0 {
                            self.set_cursor(cy, cx);
                            self.set_status("%");
                            return true;
                        }
                        depth -= 1;
                    }
                }
                FindDirection::Backward => {
                    if c == mate_close {
                        depth += 1;
                    } else if c == mate_open {
                        if depth == 0 {
                            self.set_cursor(cy, cx);
                            self.set_status("%");
                            return true;
                        }
                        depth -= 1;
                    }
                }
            }
            let ok = match dir {
                FindDirection::Forward => self.advance_pos(&mut cy, &mut cx),
                FindDirection::Backward => self.retreat_pos(&mut cy, &mut cx),
            };
            if !ok {
                break;
            }
        }
        false
    }

    fn char_at(&self, y: usize, x: usize) -> Option<char> {
        self.current_buffer().line(y)?.chars().nth(x)
    }

    fn word_under_cursor(&self) -> Option<String> {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let line = self.current_buffer().line(y)?;
        let chars: Vec<char> = line.chars().collect();
        if x >= chars.len() || !is_word_char(chars[x]) {
            return None;
        }
        let mut s = x;
        let mut e = x + 1;
        while s > 0 && is_word_char(chars[s - 1]) {
            s -= 1;
        }
        while e < chars.len() && is_word_char(chars[e]) {
            e += 1;
        }
        Some(chars[s..e].iter().collect())
    }

    fn file_token_under_cursor(&self) -> Option<String> {
        let y = self.current_window.cursor_y;
        let x = self.current_window.cursor_x;
        let line = self.current_buffer().line(y)?;
        let chars: Vec<char> = line.chars().collect();
        if x >= chars.len() || !is_file_char(chars[x]) {
            return None;
        }
        let mut s = x;
        let mut e = x + 1;
        while s > 0 && is_file_char(chars[s - 1]) {
            s -= 1;
        }
        while e < chars.len() && is_file_char(chars[e]) {
            e += 1;
        }
        Some(chars[s..e].iter().collect())
    }

    fn resolve_path_like_token(&self, token: &str) -> PathBuf {
        let p = PathBuf::from(token);
        if p.is_absolute() {
            return p;
        }
        if let Some(base) = self.current_buffer().path.as_ref().and_then(|p| p.parent()) {
            return base.join(p);
        }
        p
    }

    pub fn wrapped_visual_row_for_window_cursor(&self, win: &Window, width: usize) -> usize {
        let Some(buf) = self.buffer_by_id(win.buffer_id) else {
            return 0;
        };
        let width = width.max(1);
        let mut rows = 0usize;
        for y in 0..win.cursor_y {
            rows += wrapped_rows_for_line(buf.line_len_chars(y), width);
        }
        rows + (win.cursor_x / width)
    }

    fn wrapped_visual_row_for_cursor(&self, width: usize) -> usize {
        self.wrapped_visual_row_for_window_cursor(&self.current_window, width)
    }

    fn set_cursor(&mut self, y: usize, x: usize) {
        self.current_window.cursor_y = y;
        self.current_window.cursor_x = x;
        self.clamp_cursor();
    }

    fn advance_pos(&self, y: &mut usize, x: &mut usize) -> bool {
        let buf = self.current_buffer();
        if *y >= buf.line_count() {
            return false;
        }
        let len = buf.line_len_chars(*y);
        if *x < len {
            *x += 1;
            return true;
        }
        if *y + 1 < buf.line_count() {
            *y += 1;
            *x = 0;
            return true;
        }
        false
    }

    fn retreat_pos(&self, y: &mut usize, x: &mut usize) -> bool {
        if *x > 0 {
            *x -= 1;
            return true;
        }
        if *y > 0 {
            *y -= 1;
            *x = self.current_buffer().line_len_chars(*y);
            if *x > 0 {
                *x -= 1;
            }
            return true;
        }
        false
    }

    fn move_left(&mut self) {
        self.current_window.cursor_x = self.current_window.cursor_x.saturating_sub(1);
    }

    fn page_step_half(&self) -> usize {
        (self.last_view_rows / 2).max(1)
    }

    fn page_step_full(&self) -> usize {
        self.last_view_rows.max(1)
    }

    fn scroll_view_lines(&mut self, delta: isize) {
        if delta == 0 {
            return;
        }
        if self.current_window.wrap {
            let n = delta.unsigned_abs();
            for _ in 0..n {
                if delta > 0 {
                    self.move_down();
                } else {
                    self.move_up();
                }
            }
            return;
        }

        let max_y = self.current_buffer().line_count().saturating_sub(1);
        let max_offset = max_y;
        let next = if delta > 0 {
            self.current_window
                .row_offset
                .saturating_add(delta as usize)
                .min(max_offset)
        } else {
            self.current_window
                .row_offset
                .saturating_sub(delta.unsigned_abs())
        };
        self.current_window.row_offset = next;

        let view_rows = self.last_view_rows.max(1);
        if self.current_window.cursor_y < self.current_window.row_offset {
            self.current_window.cursor_y = self.current_window.row_offset.min(max_y);
        } else {
            let bottom = self.current_window.row_offset + view_rows - 1;
            if self.current_window.cursor_y > bottom {
                self.current_window.cursor_y = bottom.min(max_y);
            }
        }
        self.clamp_cursor();
        self.sync_active_window_to_state();
    }

    fn move_right(&mut self) {
        let max_x = self.current_buffer().line_len_chars(self.current_window.cursor_y);
        self.current_window.cursor_x = (self.current_window.cursor_x + 1).min(max_x);
    }

    fn move_to_screen_line(&mut self, target: ScreenLineTarget) {
        if self.current_window.wrap {
            // Minimal implementation is line-based even when wrap is on.
        }
        let view_rows = self.last_view_rows.max(1);
        let max_y = self.current_buffer().line_count().saturating_sub(1);
        let row = match target {
            ScreenLineTarget::Top => self.current_window.row_offset,
            ScreenLineTarget::Middle => self.current_window.row_offset + (view_rows.saturating_sub(1) / 2),
            ScreenLineTarget::Bottom => self.current_window.row_offset + view_rows.saturating_sub(1),
        }
        .min(max_y);
        self.current_window.cursor_y = row;
        self.move_first_nonblank();
        self.clamp_cursor();
        self.sync_active_window_to_state();
    }

    fn recenter_cursor(&mut self, target: ScreenLineTarget) {
        if self.current_window.wrap {
            // Minimal implementation is line-based even when wrap is on.
        }
        let view_rows = self.last_view_rows.max(1);
        let max_y = self.current_buffer().line_count().saturating_sub(1);
        let desired = match target {
            ScreenLineTarget::Top => self.current_window.cursor_y,
            ScreenLineTarget::Middle => self
                .current_window
                .cursor_y
                .saturating_sub(view_rows.saturating_sub(1) / 2),
            ScreenLineTarget::Bottom => self.current_window.cursor_y.saturating_add(1).saturating_sub(view_rows),
        };
        self.current_window.row_offset = desired.min(max_y);
        self.sync_active_window_to_state();
    }

    fn move_right_if_possible(&mut self) {
        let max_x = self.current_buffer().line_len_chars(self.current_window.cursor_y);
        if self.current_window.cursor_x < max_x {
            self.current_window.cursor_x += 1;
        }
    }

    fn move_up(&mut self) {
        self.current_window.cursor_y = self.current_window.cursor_y.saturating_sub(1);
        self.clamp_cursor();
    }

    fn move_down(&mut self) {
        let max_y = self.current_buffer().line_count().saturating_sub(1);
        self.current_window.cursor_y = (self.current_window.cursor_y + 1).min(max_y);
        self.clamp_cursor();
    }

    fn move_line_start(&mut self) {
        self.current_window.cursor_x = 0;
    }

    fn move_line_end(&mut self) {
        self.current_window.cursor_x = self.current_buffer().line_len_chars(self.current_window.cursor_y);
    }

    fn move_first_nonblank(&mut self) {
        self.current_window.cursor_x = self.current_buffer().first_nonblank_x(self.current_window.cursor_y);
    }

    fn move_buffer_start(&mut self) {
        self.current_window.cursor_y = 0;
        self.current_window.cursor_x = 0;
    }

    fn move_buffer_end(&mut self) {
        let last = self.current_buffer().line_count().saturating_sub(1);
        self.current_window.cursor_y = last;
        self.current_window.cursor_x = self.current_buffer().line_len_chars(last);
    }

    fn clamp_cursor(&mut self) {
        let id = self.current_window.buffer_id;
        let buffer = &self.buffers[id];
        self.current_window.clamp_to_buffer(buffer);
    }

    fn with_current_mut<R>(&mut self, f: impl FnOnce(&mut Buffer, &mut Window) -> R) -> R {
        let id = self.current_window.buffer_id;
        let buffer = &mut self.buffers[id];
        let window = &mut self.current_window;
        f(buffer, window)
    }

    pub fn snapshot(&self, max_lines: usize) -> String {
        let mut out = String::new();
        let mode_name = match &self.mode {
            Mode::Normal => "NORMAL".to_string(),
            Mode::Insert => "INSERT".to_string(),
            Mode::Visual(state) => match state.kind {
                VisualKind::Char => "VISUAL".to_string(),
                VisualKind::Line => "VISUAL-LINE".to_string(),
            },
            Mode::CommandLine(state) => match state.kind {
                CommandLineKind::Ex => "CMDLINE(:)".to_string(),
                CommandLineKind::SearchForward => "CMDLINE(/)".to_string(),
                CommandLineKind::SearchBackward => "CMDLINE(?)".to_string(),
            },
        };

        let buf = self.current_buffer();
        out.push_str(&format!(
            "[{mode_name}] {}{}  cursor=({}, {})  tab={}/{} win={}/{} {:?}\n",
            buf.display_name(),
            if buf.modified { " [+]" } else { "" },
            self.current_window.cursor_y + 1,
            self.current_window.cursor_x + 1,
            self.current_tab_number(),
            self.tab_count(),
            self.current_window_index + 1,
            self.window_count(),
            self.window_layout()
        ));
        out.push_str(&format!("status: {}\n", self.status()));

        let start = self.current_window.row_offset.min(buf.line_count().saturating_sub(1));
        let end = (start + max_lines).min(buf.line_count());
        for y in start..end {
            let marker = if y == self.current_window.cursor_y { '>' } else { ' ' };
            let line = buf.line(y).unwrap_or("");
            out.push_str(&format!("{marker}{:>4} | {line}\n", y + 1));
            if y == self.current_window.cursor_y {
                let caret_pad = " ".repeat(self.current_window.cursor_x);
                out.push_str(&format!("     | {caret_pad}^\n"));
            }
        }
        out
    }
}

#[derive(Debug, Clone)]
enum VisualSelection {
    CharSingleLine {
        y: usize,
        sx: usize,
        ex_exclusive: usize,
    },
    LineRange {
        sy: usize,
        ey: usize,
    },
}

impl CommandLineState {
    pub fn new(kind: CommandLineKind) -> Self {
        Self {
            kind,
            input: String::new(),
            cursor: 0,
        }
    }
}

fn char_idx_to_byte(s: &str, char_idx: usize) -> usize {
    if char_idx == 0 {
        return 0;
    }
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_blank_line(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

fn is_file_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' )
}

fn find_in_slice(hay: &str, needle: &str, ignore_case: bool) -> Option<usize> {
    if !ignore_case {
        return hay.find(needle);
    }
    let hay_l = hay.to_ascii_lowercase();
    let needle_l = needle.to_ascii_lowercase();
    hay_l.find(&needle_l)
}

fn rfind_in_slice(hay: &str, needle: &str, ignore_case: bool) -> Option<usize> {
    if !ignore_case {
        return hay.rfind(needle);
    }
    let hay_l = hay.to_ascii_lowercase();
    let needle_l = needle.to_ascii_lowercase();
    hay_l.rfind(&needle_l)
}

fn wrapped_rows_for_line(char_len: usize, width: usize) -> usize {
    let width = width.max(1);
    let cells = char_len.max(1);
    (cells + width - 1) / width
}

fn delete_range_single_line(
    buf: &mut Buffer,
    y: usize,
    sx: usize,
    ey: usize,
    ex: usize,
) -> Option<String> {
    if y != ey {
        return None;
    }
    let line = buf.lines.get_mut(y)?;
    let bs = char_idx_to_byte(line, sx);
    let be = char_idx_to_byte(line, ex);
    if bs >= be || be > line.len() {
        return None;
    }
    let removed = line[bs..be].to_string();
    line.replace_range(bs..be, "");
    buf.modified = true;
    Some(removed)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::Editor;
    use crate::keys::parse_key_stream;

    #[test]
    fn insert_and_delete_line() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("abc"));
        e.feed_keys(&parse_key_stream("dd"));
        assert_eq!(e.current_buffer().line(0), Some(""));
    }

    #[test]
    fn ex_from_command_line_mode() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream(":help<CR>"));
        assert_eq!(e.current_buffer().display_name(), "[Help]");
        assert_eq!(e.status(), "help");
    }

    #[test]
    fn command_line_history_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream(":set number<CR>"));
        assert!(e.current_number());

        e.feed_keys(&parse_key_stream(":<Up><CR>"));
        assert!(e.current_number());
        assert!(e.status().contains("number=on"));

        e.feed_keys(&parse_key_stream("ialpha beta alpha<Esc>0/alpha<CR>"));
        assert_eq!(e.current_window.cursor_x, 11);

        e.feed_keys(&parse_key_stream("/<Up>"));
        assert_eq!(e.status(), "/alpha");
        e.feed_keys(&parse_key_stream("<Down>"));
        assert_eq!(e.status(), "/");
    }

    #[test]
    fn command_line_ex_completion_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream(":sp<Tab><CR>"));
        assert_eq!(e.window_count(), 2);

        e.feed_keys(&parse_key_stream(":set nu<Tab><CR>"));
        assert!(e.current_number());

        e.feed_keys(&parse_key_stream(":set nohl<Tab><CR>"));
        assert!(!e.hlsearch());

        e.feed_keys(&parse_key_stream(":set fi<Tab>rust<CR>"));
        assert_eq!(e.current_filetype(), "rust");
    }

    #[test]
    fn tabstop_affects_insert_tab_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream(":set tabstop=2<CR>i<Tab><Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("  "));
        assert_eq!(e.current_tabstop(), 2);
    }

    #[test]
    fn word_motion_and_yank_paste() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0w"));
        assert_eq!(e.current_window.cursor_x, 4);
        e.feed_keys(&parse_key_stream("yyp"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("abc def"));
        assert_eq!(e.current_buffer().line(1), Some("abc def"));
    }

    #[test]
    fn undo_redo_basic() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("abc"));
        e.feed_keys(&parse_key_stream("u"));
        assert_eq!(e.current_buffer().line(0), Some("ab"));
        e.feed_keys(&parse_key_stream("<C-r>"));
        assert_eq!(e.current_buffer().line(0), Some("abc"));
    }

    #[test]
    fn search_forward_and_repeat() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ialpha beta alpha<Esc>0"));
        e.feed_keys(&parse_key_stream("/alpha<CR>"));
        assert_eq!(e.current_window.cursor_x, 11);
        e.feed_keys(&parse_key_stream("n"));
        assert_eq!(e.current_window.cursor_x, 0);
        e.feed_keys(&parse_key_stream("N"));
        assert_eq!(e.current_window.cursor_x, 11);
    }

    #[test]
    fn search_backward() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ialpha beta alpha<Esc>$"));
        e.feed_keys(&parse_key_stream("?alpha<CR>"));
        assert_eq!(e.current_window.cursor_x, 11);
    }

    #[test]
    fn star_hash_search_word_under_cursor() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ialpha beta alpha<Esc>0*"));
        assert_eq!(e.current_window.cursor_x, 11);
        e.feed_keys(&parse_key_stream("#"));
        assert_eq!(e.current_window.cursor_x, 0);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ialpha beta alpha<Esc>0g*"));
        assert_eq!(e.current_window.cursor_x, 11);
        e.feed_keys(&parse_key_stream("g#"));
        assert_eq!(e.current_window.cursor_x, 0);
    }

    #[test]
    fn search_ignorecase_smartcase_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iAlpha alpha<Esc>0"));

        e.feed_keys(&parse_key_stream("/alpha<CR>"));
        assert_eq!(e.current_window.cursor_x, 6);

        e.feed_keys(&parse_key_stream(":set ignorecase<CR>0/alpha<CR>"));
        assert_eq!(e.current_window.cursor_x, 6);
        e.feed_keys(&parse_key_stream("N"));
        assert_eq!(e.current_window.cursor_x, 0);

        e.feed_keys(&parse_key_stream(":set smartcase<CR>0/Alpha<CR>"));
        assert_eq!(e.current_window.cursor_x, 0);
        e.feed_keys(&parse_key_stream("n"));
        assert_eq!(e.current_window.cursor_x, 0);
    }

    #[test]
    fn find_char_and_repeat_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi def<Esc>0fd"));
        assert_eq!(e.current_window.cursor_x, 4);

        e.feed_keys(&parse_key_stream(";"));
        assert_eq!(e.current_window.cursor_x, 12);

        e.feed_keys(&parse_key_stream(","));
        assert_eq!(e.current_window.cursor_x, 4);

        e.feed_keys(&parse_key_stream("0td"));
        assert_eq!(e.current_window.cursor_x, 3);

        e.feed_keys(&parse_key_stream("Fb"));
        assert_eq!(e.current_window.cursor_x, 1);
    }

    #[test]
    fn percent_matching_bracket_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("i(a[b]c)<Esc>0%"));
        assert_eq!(e.current_window.cursor_x, 6);
        e.feed_keys(&parse_key_stream("%"));
        assert_eq!(e.current_window.cursor_x, 0);
    }

    #[test]
    fn change_motion_enters_insert() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0wclX<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("abc Xef"));
    }

    #[test]
    fn change_line_cc() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>ccZZ<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("ZZ"));
    }

    #[test]
    fn dw_cw_yw_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0yw"));
        e.feed_keys(&parse_key_stream("wP"));
        assert_eq!(e.current_buffer().line(0), Some("abc abcdef ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0dw"));
        assert_eq!(e.current_buffer().line(0), Some(" def"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0cwX<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("X def"));
    }

    #[test]
    fn text_object_iw_aw_for_operators_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0wdiw"));
        assert_eq!(e.current_buffer().line(0), Some("abc  ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0wyawP"));
        assert_eq!(e.current_buffer().line(0), Some("abc def def ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0wciwX<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("abc X ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0wdaw"));
        assert_eq!(e.current_buffer().line(0), Some("abc ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc \"def ghi\" xyz<Esc>0f\"ldi\""));
        assert_eq!(e.current_buffer().line(0), Some("abc \"\" xyz"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc \"def ghi\" xyz<Esc>0f\"lda\""));
        assert_eq!(e.current_buffer().line(0), Some("abc  xyz"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ix (abc def) y<Esc>0f(di)"));
        assert_eq!(e.current_buffer().line(0), Some("x () y"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR><CR>c<CR>d<Esc>ggdip"));
        assert_eq!(e.current_buffer().line_count(), 3);
        assert_eq!(e.current_buffer().line(0), Some(""));
        assert_eq!(e.current_buffer().line(1), Some("c"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR><CR>c<CR>d<Esc>ggdap"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("c"));
    }

    #[test]
    fn visual_char_yank_and_delete() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdef<Esc>0vlllyp"));
        assert_eq!(e.current_buffer().line(0), Some("abcdabcdef"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdef<Esc>0vld"));
        assert_eq!(e.current_buffer().line(0), Some("cdef"));
    }

    #[test]
    fn visual_word_text_object_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0wviwd"));
        assert_eq!(e.current_buffer().line(0), Some("abc  ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0wvawd"));
        assert_eq!(e.current_buffer().line(0), Some("abc ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ix (abc def) y<Esc>0f(va)d"));
        assert_eq!(e.current_buffer().line(0), Some("x  y"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR><CR>c<CR>d<Esc>ggvapd"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("c"));
    }

    #[test]
    fn visual_line_yank_and_delete() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<Esc>ggVjyP"));
        assert_eq!(e.current_buffer().line_count(), 5);
        assert_eq!(e.current_buffer().line(0), Some("a"));
        assert_eq!(e.current_buffer().line(1), Some("a"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<Esc>ggVjd"));
        assert_eq!(e.current_buffer().line_count(), 1);
        assert_eq!(e.current_buffer().line(0), Some("c"));
    }

    #[test]
    fn count_basic_motions_and_ops() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<CR>d<Esc>gg"));
        e.feed_keys(&parse_key_stream("3j"));
        assert_eq!(e.current_window.cursor_y, 3);

        e.feed_keys(&parse_key_stream("3gg"));
        assert_eq!(e.current_window.cursor_y, 2);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdef<Esc>02x"));
        assert_eq!(e.current_buffer().line(0), Some("cdef"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<CR>d<Esc>gg3dd"));
        assert_eq!(e.current_buffer().line_count(), 1);
        assert_eq!(e.current_buffer().line(0), Some("d"));
    }

    #[test]
    fn operator_pending_count_word_motions_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi jkl<Esc>0d2w"));
        assert_eq!(e.current_buffer().line(0), Some(" ghi jkl"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi jkl<Esc>03dw"));
        assert_eq!(e.current_buffer().line(0), Some(" jkl"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0y2wP"));
        assert_eq!(e.current_buffer().line(0), Some("abc defabc def ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi jkl<Esc>0c2wX<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("X ghi jkl"));
    }

    #[test]
    fn delete_line_motion_dj_dk_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<CR>d<Esc>ggdj"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("c"));
        assert_eq!(e.current_buffer().line(1), Some("d"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<CR>d<Esc>Gdk"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("a"));
        assert_eq!(e.current_buffer().line(1), Some("b"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<CR>d<CR>e<Esc>gg2dj"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("d"));
    }

    #[test]
    fn ctrl_w_directional_focus_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("<C-w>v<C-w>h"));
        assert_eq!(e.current_window_number(), 1);
        e.feed_keys(&parse_key_stream("<C-w>l"));
        assert_eq!(e.current_window_number(), 2);
        e.feed_keys(&parse_key_stream("<C-w>W"));
        assert_eq!(e.current_window_number(), 1);
        e.feed_keys(&parse_key_stream("<C-w><C-w>"));
        assert_eq!(e.current_window_number(), 2);
        e.feed_keys(&parse_key_stream("<C-w>p"));
        assert_eq!(e.current_window_number(), 1);
        e.feed_keys(&parse_key_stream("<C-w>b"));
        assert_eq!(e.current_window_number(), 2);
        e.feed_keys(&parse_key_stream("<C-w>t"));
        assert_eq!(e.current_window_number(), 1);
        let before = e.current_window_number();
        e.feed_keys(&parse_key_stream("<C-w>="));
        assert_eq!(e.current_window_number(), before);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("<C-w>s<C-w>k"));
        assert_eq!(e.current_window_number(), 1);
        e.feed_keys(&parse_key_stream("<C-w>j"));
        assert_eq!(e.current_window_number(), 2);
        e.feed_keys(&parse_key_stream("<C-w>t"));
        assert_eq!(e.current_window_number(), 1);
        e.feed_keys(&parse_key_stream("<C-w>b"));
        assert_eq!(e.current_window_number(), 2);

        e.feed_keys(&parse_key_stream("<C-w>o"));
        assert_eq!(e.window_count(), 1);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("<C-w>v<C-w>T"));
        assert_eq!(e.tab_count(), 2);
        assert_eq!(e.window_count(), 1);
    }

    #[test]
    fn ensure_visible_wrap_uses_visual_rows() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdefghij<Esc>"));
        e.set_current_wrap(true);
        e.current_window.cursor_x = 9;
        e.current_window.cursor_y = 0;
        e.ensure_visible(2, 4);
        assert_eq!(e.current_window.row_offset, 1);
        assert_eq!(e.current_window.col_offset, 0);
    }

    #[test]
    fn ctrl_d_u_f_b_page_motions_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("i1<CR>2<CR>3<CR>4<CR>5<CR>6<CR>7<CR>8<CR>9<CR>10<Esc>gg"));
        e.ensure_visible(6, 80);

        e.feed_keys(&parse_key_stream("<C-d>"));
        assert_eq!(e.current_window.cursor_y, 3);

        e.feed_keys(&parse_key_stream("<C-u>"));
        assert_eq!(e.current_window.cursor_y, 0);

        e.feed_keys(&parse_key_stream("<C-f>"));
        assert_eq!(e.current_window.cursor_y, 6);

        e.feed_keys(&parse_key_stream("<C-b>"));
        assert_eq!(e.current_window.cursor_y, 0);
    }

    #[test]
    fn ctrl_e_y_scroll_view_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("i1<CR>2<CR>3<CR>4<CR>5<CR>6<Esc>gg"));
        e.ensure_visible(3, 80);
        assert_eq!(e.current_window.row_offset, 0);
        assert_eq!(e.current_window.cursor_y, 0);

        e.feed_keys(&parse_key_stream("<C-e>"));
        assert_eq!(e.current_window.row_offset, 1);
        assert_eq!(e.current_window.cursor_y, 1);

        e.feed_keys(&parse_key_stream("2<C-e>"));
        assert_eq!(e.current_window.row_offset, 3);
        assert_eq!(e.current_window.cursor_y, 3);

        e.feed_keys(&parse_key_stream("<C-y>"));
        assert_eq!(e.current_window.row_offset, 2);
        assert_eq!(e.current_window.cursor_y, 3);
    }

    #[test]
    fn replace_char_r_and_count() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdef<Esc>0rX"));
        assert_eq!(e.current_buffer().line(0), Some("Xbcdef"));

        e.feed_keys(&parse_key_stream("02rY"));
        assert_eq!(e.current_buffer().line(0), Some("YYcdef"));
    }

    #[test]
    fn dot_repeat_minimal_supported_changes() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdef<Esc>0x."));
        assert_eq!(e.current_buffer().line(0), Some("cdef"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<CR>d<Esc>ggdd."));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(0), Some("c"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def ghi<Esc>0dw."));
        assert_eq!(e.current_buffer().line(0), Some(" ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>yyp."));
        assert_eq!(e.current_buffer().line_count(), 3);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabcdef<Esc>0rXl."));
        assert_eq!(e.current_buffer().line(0), Some("XXcdef"));
    }

    #[test]
    fn registers_minimal_named_numbered_blackhole() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>\"ayy\"ap"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(1), Some("abc"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>\"ayy\"Ayy"));
        e.feed_keys(&parse_key_stream("\"ap"));
        assert_eq!(e.current_buffer().line_count(), 3);
        assert_eq!(e.current_buffer().line(1), Some("abc"));
        assert_eq!(e.current_buffer().line(2), Some("abc"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<Esc>ggyyj\"_ddp"));
        // black-hole delete should not clobber unnamed (yy result "a")
        assert_eq!(e.current_buffer().line_count(), 3);
        assert_eq!(e.current_buffer().line(2), Some("a"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ix<CR>y<CR>z<Esc>ggyyjdd\"0p\"1p"));
        // "0 = yank, "1 = latest delete
        assert_eq!(e.current_buffer().line_count(), 4);
        assert_eq!(e.current_buffer().line(2), Some("x"));
        assert_eq!(e.current_buffer().line(3), Some("y"));
    }

    #[test]
    fn macros_record_and_replay_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<CR>b<CR>c<Esc>gg"));
        // Record: append !, go down
        e.feed_keys(&parse_key_stream("qaA!<Esc>jq"));
        assert_eq!(e.current_buffer().line(0), Some("a!"));

        e.feed_keys(&parse_key_stream("@a"));
        assert_eq!(e.current_buffer().line(1), Some("b!"));

        e.feed_keys(&parse_key_stream("@@"));
        assert_eq!(e.current_buffer().line(2), Some("c!"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("i1<CR>2<CR>3<CR>4<Esc>ggqaA.<Esc>jq"));
        // stop recording with final q, then replay twice
        e.feed_keys(&parse_key_stream("2@a"));
        assert_eq!(e.current_buffer().line(0), Some("1."));
        assert_eq!(e.current_buffer().line(1), Some("2."));
        assert_eq!(e.current_buffer().line(2), Some("3."));
    }

    #[test]
    fn macros_append_and_recursion_guard_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>0qaA!<Esc>q"));
        e.feed_keys(&parse_key_stream("qAA?<Esc>q"));
        e.feed_keys(&parse_key_stream("0@a"));
        assert_eq!(e.current_buffer().line(0), Some("abc!?!?"));

        let mut e = Editor::new();
        // self-recursive macro should stop with guard
        e.named_macros.insert('a', parse_key_stream("@a"));
        e.feed_keys(&parse_key_stream("@a"));
        assert!(e.status().contains("macro"));
    }

    #[test]
    fn macro_register_shared_fallback_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>0qaA!<Esc>q"));
        let reg_text = e.named_registers.get(&'a').map(|r| r.text.clone()).unwrap_or_default();
        assert!(reg_text.contains("<Esc>"));

        e.named_macros.remove(&'a');
        e.feed_keys(&parse_key_stream("0@a"));
        assert_eq!(e.current_buffer().line(0), Some("abc!!"));
    }

    #[test]
    fn gf_opens_file_under_cursor_minimal() {
        let path = std::env::temp_dir().join(format!(
            "rustvim_gf_test_{}_{}.txt",
            std::process::id(),
            1
        ));
        fs::write(&path, "hello gf").unwrap();

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream(&format!("i{}<Esc>0gf", path.display())));
        assert!(e.current_buffer().display_name().contains("rustvim_gf_test_"));
        assert_eq!(e.current_buffer().line(0), Some("hello gf"));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn marks_and_jumplist_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<CR>def<CR>ghi<Esc>gg0"));
        e.feed_keys(&parse_key_stream("maG0"));
        e.feed_keys(&parse_key_stream("'a"));
        assert_eq!(e.current_window.cursor_y, 0);
        assert_eq!(e.current_window.cursor_x, 0);

        e.feed_keys(&parse_key_stream("`a"));
        assert_eq!(e.current_window.cursor_y, 0);
        assert_eq!(e.current_window.cursor_x, 0);

        e.feed_keys(&parse_key_stream("G$"));
        let y_before = e.current_window.cursor_y;
        e.feed_keys(&parse_key_stream("gg"));
        assert_eq!(e.current_window.cursor_y, 0);
        e.feed_keys(&parse_key_stream("<C-o>"));
        assert_eq!(e.current_window.cursor_y, 0);
        e.feed_keys(&parse_key_stream("<C-i>"));
        assert_eq!(e.current_window.cursor_y, y_before);
    }

    #[test]
    fn ctrl_caret_switches_alternate_buffer_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(std::path::PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(std::path::PathBuf::from("b.txt")).unwrap();
        assert!(e.current_buffer().display_name().contains("b.txt"));

        e.feed_keys(&parse_key_stream("<C-^>"));
        assert!(e.current_buffer().display_name().contains("a.txt"));

        e.feed_keys(&parse_key_stream("<C-6>"));
        assert!(e.current_buffer().display_name().contains("b.txt"));
    }

    #[test]
    fn normal_aliases_join_swapcase_and_tab_keys_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0lllD"));
        assert_eq!(e.current_buffer().line(0), Some("abc"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0CXYZ<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("XYZ"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>Yp"));
        assert_eq!(e.current_buffer().line_count(), 2);
        assert_eq!(e.current_buffer().line(1), Some("abc"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc def<Esc>0lllsX<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("abcXdef"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>SZZ<Esc>"));
        assert_eq!(e.current_buffer().line(0), Some("ZZ"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<CR>  def<CR>ghi<Esc>ggJ"));
        assert_eq!(e.current_buffer().line(0), Some("abc def"));
        e.feed_keys(&parse_key_stream("2J"));
        assert_eq!(e.current_buffer().line(0), Some("abc def ghi"));

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iAbC!<Esc>0~2~"));
        assert_eq!(e.current_buffer().line(0), Some("aBc!"));

        let mut e = Editor::new();
        e.tabnew(None).unwrap();
        e.tabnew(None).unwrap();
        assert_eq!(e.tab_count(), 3);
        let t3 = e.current_tab_number();
        e.feed_keys(&parse_key_stream("gT"));
        assert_eq!(e.current_tab_number(), t3 - 1);
        e.feed_keys(&parse_key_stream("gt"));
        assert_eq!(e.current_tab_number(), t3);
        e.feed_keys(&parse_key_stream("2gt"));
        assert_eq!(e.current_tab_number(), 2);
    }

    #[test]
    fn screen_line_motions_and_recenter_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream(
            "i1<CR>2<CR>3<CR>4<CR>5<CR>6<CR>7<CR>8<Esc>gg",
        ));
        e.ensure_visible(5, 80);
        e.current_window.row_offset = 2; // visible: 3..7

        e.feed_keys(&parse_key_stream("H"));
        assert_eq!(e.current_window.cursor_y, 2);
        e.feed_keys(&parse_key_stream("M"));
        assert_eq!(e.current_window.cursor_y, 4);
        e.feed_keys(&parse_key_stream("L"));
        assert_eq!(e.current_window.cursor_y, 6);

        e.feed_keys(&parse_key_stream("zt"));
        assert_eq!(e.current_window.row_offset, 6);
        e.feed_keys(&parse_key_stream("ggjjzz"));
        assert_eq!(e.current_window.row_offset, 0);
        e.feed_keys(&parse_key_stream("zb"));
        assert_eq!(e.current_window.row_offset, 0);
        e.feed_keys(&parse_key_stream("Gzb"));
        assert_eq!(e.current_window.row_offset, 3);
    }

    #[test]
    fn zz_zq_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ZQ"));
        assert!(e.should_quit());

        let path = std::env::temp_dir().join(format!(
            "rustvim_zz_test_{}_{}.txt",
            std::process::id(),
            1
        ));
        let _ = fs::remove_file(&path);
        let mut e = Editor::new();
        e.open_in_new_buffer(path.clone()).unwrap();
        e.feed_keys(&parse_key_stream("ihello<Esc>ZZ"));
        assert!(e.should_quit());
        assert_eq!(fs::read_to_string(&path).ok().as_deref(), Some("hello"));
        let _ = fs::remove_file(path);
    }
}
