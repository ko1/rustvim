use std::path::PathBuf;
use std::process::Command;

use crate::buffer::Buffer;
use crate::editor::Editor;
use crate::keys::Key;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExCommand {
    pub name: String,
    pub bang: bool,
    pub args: Vec<String>,
}

pub fn parse(input: &str) -> Option<ExCommand> {
    let mut s = input.trim();
    if let Some(rest) = s.strip_prefix(':') {
        s = rest.trim_start();
    }
    if s.is_empty() {
        return None;
    }
    if let Some(shell) = s.strip_prefix('!') {
        return Some(ExCommand {
            name: "!".to_string(),
            bang: false,
            args: vec![shell.to_string()],
        });
    }

    let mut split_at = s.len();
    for (idx, ch) in s.char_indices() {
        if ch.is_whitespace() {
            split_at = idx;
            break;
        }
    }
    let head = &s[..split_at];
    let tail = s[split_at..].trim();
    let (name, bang) = if let Some(head) = head.strip_suffix('!') {
        (head.to_string(), true)
    } else {
        (head.to_string(), false)
    };
    let args = if tail.is_empty() {
        Vec::new()
    } else {
        tail.split_whitespace().map(ToString::to_string).collect()
    };
    Some(ExCommand { name, bang, args })
}

pub fn execute(editor: &mut Editor, input: &str) {
    if try_execute_substitute(editor, input) {
        return;
    }

    let Some(cmd) = parse(input) else {
        editor.set_status("empty command");
        return;
    };

    if cmd.name != "command" {
        if let Some(mut rhs) = editor.user_ex_command(&cmd.name).map(ToString::to_string) {
            if !cmd.args.is_empty() {
                rhs.push(' ');
                rhs.push_str(&cmd.args.join(" "));
            }
            if !editor.enter_ex_command_expansion(16) {
                editor.set_status("ex command recursion too deep");
                return;
            }
            execute(editor, &rhs);
            editor.leave_ex_command_expansion();
            return;
        }
    }

    match cmd.name.as_str() {
        "w" | "write" => {
            let path = cmd.args.first().map(PathBuf::from);
            match editor.write_current_buffer(path) {
                Ok(path) => editor.set_status(format!("written {}", path.display())),
                Err(err) => editor.set_status(format!("write error: {err}")),
            }
        }
        "wa" | "wall" => match editor.write_all_buffers() {
            Ok(n) => editor.set_status(format!("write all: {n} buffers")),
            Err(err) => editor.set_status(format!("write all error: {err}")),
        },
        "wqa" | "wqall" | "xa" | "xall" => match editor.write_all_buffers() {
            Ok(n) => {
                editor.request_quit();
                editor.set_status(format!("write all: {n} buffers and quit"));
            }
            Err(err) => editor.set_status(format!("write all error: {err}")),
        },
        "q" | "quit" => {
            if editor.current_buffer().modified && !cmd.bang {
                editor.set_status("E37: No write since last change (add ! to override)");
            } else {
                if editor.window_count() > 1 {
                    editor.close_current_window();
                    editor.set_status("closed window");
                } else if editor.tab_count() > 1 {
                    editor.close_current_tab();
                    editor.set_status("closed tab");
                } else {
                    editor.request_quit();
                    editor.set_status("quit");
                }
            }
        }
        "qa" | "qall" => {
            if any_modified_buffers(editor) && !cmd.bang {
                editor.set_status("E37: No write since last change (add ! to override)");
            } else {
                editor.request_quit();
                editor.set_status("qall");
            }
        }
        "wq" => {
            let path = cmd.args.first().map(PathBuf::from);
            match editor.write_current_buffer(path) {
                Ok(path) => {
                    if editor.window_count() > 1 {
                        editor.close_current_window();
                        editor.set_status(format!("written {} and closed window", path.display()));
                    } else if editor.tab_count() > 1 {
                        editor.close_current_tab();
                        editor.set_status(format!("written {} and closed tab", path.display()));
                    } else {
                        editor.request_quit();
                        editor.set_status(format!("written {} and quit", path.display()));
                    }
                }
                Err(err) => editor.set_status(format!("write error: {err}")),
            }
        }
        "x" | "xit" => {
            if editor.current_buffer().modified {
                let path = cmd.args.first().map(PathBuf::from);
                match editor.write_current_buffer(path) {
                    Ok(path) => {
                        if editor.window_count() > 1 {
                            editor.close_current_window();
                            editor.set_status(format!("written {} and closed window", path.display()));
                        } else if editor.tab_count() > 1 {
                            editor.close_current_tab();
                            editor.set_status(format!("written {} and closed tab", path.display()));
                        } else {
                            editor.request_quit();
                            editor.set_status(format!("written {} and quit", path.display()));
                        }
                    }
                    Err(err) => editor.set_status(format!("write error: {err}")),
                }
            } else if editor.window_count() > 1 {
                editor.close_current_window();
                editor.set_status("closed window");
            } else if editor.tab_count() > 1 {
                editor.close_current_tab();
                editor.set_status("closed tab");
            } else {
                editor.request_quit();
                editor.set_status("quit");
            }
        }
        "e" | "edit" => {
            if editor.current_buffer().modified && !cmd.bang {
                editor.set_status("E37: No write since last change (add ! to override)");
                return;
            }
            if let Some(path) = cmd.args.first() {
                if path == "#" {
                    if editor.switch_to_alternate_buffer() {
                        editor.set_status(format!("buffer {}", editor.current_buffer().display_name()));
                    } else {
                        editor.set_status("No alternate buffer");
                    }
                } else {
                    match Buffer::open_or_new(path) {
                        Ok(buf) => {
                            editor.replace_current_buffer(buf);
                            editor.set_status(format!("opened {path}"));
                        }
                        Err(err) => editor.set_status(format!("edit error: {err}")),
                    }
                }
            } else if editor.current_buffer().path.is_some() {
                match editor.reload_current_buffer() {
                    Ok(()) => editor.set_status("reloaded"),
                    Err(err) => editor.set_status(format!("reload error: {err}")),
                }
            } else {
                editor.set_status("E32: No file name");
            }
        }
        "help" => {
            let topic = cmd.args.first().map(|s| s.as_str()).unwrap_or("");
            editor.open_scratch_lines("[Help]", help_lines(topic));
            editor.set_status(if topic.is_empty() {
                "help"
            } else {
                "help topic"
            });
        }
        "commands" => {
            editor.open_scratch_lines("[Commands]", commands_lines());
            editor.set_status("commands");
        }
        "command" => {
            if cmd.args.is_empty() {
                editor.open_scratch_lines("[User Commands]", editor.user_ex_commands_lines());
                editor.set_status("command");
                return;
            }
            let name = &cmd.args[0];
            if cmd.args.len() == 1 {
                if let Some(rhs) = editor.user_ex_command(name) {
                    editor.set_status(format!("command {name} {rhs}"));
                } else {
                    editor.set_status(format!("command not found: {name}"));
                }
                return;
            }
            if is_builtin_ex_command_name(name) {
                editor.set_status(format!("cannot override builtin command: {name}"));
                return;
            }
            let rhs = cmd.args[1..].join(" ");
            match editor.define_user_ex_command(name.clone(), rhs.clone(), cmd.bang) {
                Ok(()) => editor.set_status(format!("command {name} {rhs}")),
                Err(err) => editor.set_status(format!("command error: {err}")),
            }
        }
        "registers" | "reg" => {
            editor.open_scratch_lines("[Registers]", editor.registers_lines());
            editor.set_status("registers");
        }
        "noh" | "nohlsearch" => {
            editor.set_hlsearch(false);
            editor.set_status("nohlsearch");
        }
        "set" | "setlocal" => execute_set(editor, &cmd.args),
        "setglobal" => editor.set_status("setglobal: not implemented in prototype"),
        "ls" | "buffers" => {
            let lines = editor.buffers_lines();
            editor.open_scratch_lines("[Buffers]", lines);
            editor.set_status("buffers");
        }
        "bnext" | "bn" => {
            if !allow_abandon_current_buffer(editor, cmd.bang) {
                return;
            }
            if editor.buffer_next() {
                editor.set_status(format!(
                    "buffer {}",
                    editor.current_buffer().display_name()
                ));
            } else {
                editor.set_status("bnext failed");
            }
        }
        "bprev" | "bp" => {
            if !allow_abandon_current_buffer(editor, cmd.bang) {
                return;
            }
            if editor.buffer_prev() {
                editor.set_status(format!(
                    "buffer {}",
                    editor.current_buffer().display_name()
                ));
            } else {
                editor.set_status("bprev failed");
            }
        }
        "buffer" | "b" => {
            let Some(arg) = cmd.args.first() else {
                editor.set_status("usage: :buffer <id|name|#>");
                return;
            };
            if !allow_abandon_current_buffer(editor, cmd.bang) {
                return;
            }
            let ok = if arg == "#" {
                editor.switch_to_alternate_buffer()
            } else if let Ok(idx1) = arg.parse::<usize>() {
                editor.switch_buffer_by_index_1based(idx1)
            } else {
                editor.switch_buffer_by_name(arg)
            };
            if ok {
                editor.set_status(format!("buffer {}", editor.current_buffer().display_name()));
            } else {
                editor.set_status(format!("buffer not found: {arg}"));
            }
        }
        "bdelete" | "bd" => {
            let target_idx = if let Some(arg) = cmd.args.first() {
                resolve_buffer_target_0based(editor, arg)
            } else {
                Some(editor.current_buffer_index())
            };
            let Some(target_idx) = target_idx else {
                editor.set_status("bdelete failed");
                return;
            };
            if editor
                .buffers
                .get(target_idx)
                .map(|b| b.modified)
                .unwrap_or(false)
                && !cmd.bang
            {
                editor.set_status("E37: No write since last change (add ! to override)");
                return;
            }
            let ok = editor.delete_buffer_by_index_1based(target_idx + 1);
            if ok {
                editor.set_status(format!(
                    "bdelete; current {} ({} buffers)",
                    editor.current_buffer().display_name(),
                    editor.buffer_count()
                ));
            } else {
                editor.set_status("bdelete failed");
            }
        }
        "close" => {
            if editor.close_current_window() {
                editor.set_status("closed window");
            } else {
                editor.set_status("cannot close window");
            }
        }
        "only" => {
            if editor.close_other_windows() {
                editor.set_status("only");
            } else {
                editor.set_status("cannot close other windows");
            }
        }
        "wincmd" => {
            let Some(arg) = cmd.args.first() else {
                editor.set_status("usage: :wincmd {char}");
                return;
            };
            let mut chars = arg.chars();
            let Some(ch) = chars.next() else {
                editor.set_status("usage: :wincmd {char}");
                return;
            };
            if chars.next().is_some() {
                editor.set_status("wincmd: expected single char");
                return;
            }
            editor.feed_keys(&[Key::Ctrl('w'), Key::Char(ch)]);
        }
        "split" => {
            editor.split_current_window(crate::editor::WindowLayout::Horizontal);
            editor.set_status(format!("split ({})", editor.window_count()));
        }
        "vsplit" => {
            editor.split_current_window(crate::editor::WindowLayout::Vertical);
            editor.set_status(format!("vsplit ({})", editor.window_count()));
        }
        "tabs" => {
            let lines = editor.tabs_lines();
            editor.open_scratch_lines("[Tabs]", lines);
            editor.set_status("tabs");
        }
        "tabnew" => {
            let path = cmd.args.first().map(PathBuf::from);
            match editor.tabnew(path) {
                Ok(()) => editor.set_status(format!(
                    "tab {}/{} {}",
                    editor.current_tab_number(),
                    editor.tab_count(),
                    editor.current_buffer().display_name()
                )),
                Err(err) => editor.set_status(format!("tabnew error: {err}")),
            }
        }
        "tabnext" | "tabn" => {
            let ok = if let Some(arg) = cmd.args.first() {
                if let Ok(idx1) = arg.parse::<usize>() {
                    editor.goto_tab_number_1based(idx1)
                } else {
                    false
                }
            } else {
                editor.tabnext()
            };
            if ok {
                editor.set_status(format!("tab {}/{}", editor.current_tab_number(), editor.tab_count()));
            } else {
                editor.set_status("tabnext failed");
            }
        }
        "tabprev" | "tabp" => {
            let steps = cmd
                .args
                .first()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1)
                .max(1);
            let mut ok = false;
            for _ in 0..steps {
                ok = editor.tabprev();
            }
            if ok {
                editor.set_status(format!("tab {}/{}", editor.current_tab_number(), editor.tab_count()));
            } else {
                editor.set_status("tabprev failed");
            }
        }
        "tabfirst" | "tabfir" | "tabrewind" | "tabr" => {
            if editor.tabfirst() {
                editor.set_status(format!("tab {}/{}", editor.current_tab_number(), editor.tab_count()));
            } else {
                editor.set_status("tabfirst failed");
            }
        }
        "tablast" | "tabl" => {
            if editor.tablast() {
                editor.set_status(format!("tab {}/{}", editor.current_tab_number(), editor.tab_count()));
            } else {
                editor.set_status("tablast failed");
            }
        }
        "tabclose" => {
            let ok = if let Some(arg) = cmd.args.first() {
                if let Ok(idx1) = arg.parse::<usize>() {
                    editor.close_tab_number_1based(idx1)
                } else {
                    false
                }
            } else {
                editor.close_current_tab()
            };
            if ok {
                editor.set_status(format!("tab {}/{}", editor.current_tab_number(), editor.tab_count()));
            } else {
                editor.set_status("cannot close tab");
            }
        }
        "tabonly" => {
            if editor.tabonly() {
                editor.set_status(format!("tabonly {}/{}", editor.current_tab_number(), editor.tab_count()));
            } else {
                editor.set_status("tabonly failed");
            }
        }
        "tabmove" => {
            let target = cmd
                .args
                .first()
                .and_then(|s| parse_tabmove_target(editor, s))
                .unwrap_or(editor.tab_count());
            if editor.tabmove_to_number_1based(target) {
                editor.set_status(format!(
                    "tabmove {}/{}",
                    editor.current_tab_number(),
                    editor.tab_count()
                ));
            } else {
                editor.set_status("tabmove failed");
            }
        }
        "marks" => {
            editor.open_scratch_lines("[Marks]", editor.marks_lines());
            editor.set_status("marks");
        }
        "jumps" => {
            editor.open_scratch_lines("[Jumps]", editor.jumps_lines(100));
            editor.set_status("jumps");
        }
        "vimgrep" | "grep" => {
            let Some(raw) = cmd.args.first() else {
                editor.set_status(if cmd.name == "grep" {
                    "usage: :grep /pattern/"
                } else {
                    "usage: :vimgrep /pattern/"
                });
                return;
            };
            let Some(pattern) = parse_delimited_pattern(raw) else {
                editor.set_status(if cmd.name == "grep" {
                    "grep: expected /pattern/"
                } else {
                    "vimgrep: expected /pattern/"
                });
                return;
            };
            let n = editor.quickfix_build_from_open_buffers(&pattern);
            if n == 0 {
                editor.set_status(format!("{}: no matches for {pattern}", cmd.name));
            } else {
                let _ = editor.quickfix_jump_current();
                editor.set_status(format!("{}: {n} matches", cmd.name));
            }
        }
        "lvimgrep" | "lgrep" => {
            let Some(raw) = cmd.args.first() else {
                editor.set_status(if cmd.name == "lgrep" {
                    "usage: :lgrep /pattern/"
                } else {
                    "usage: :lvimgrep /pattern/"
                });
                return;
            };
            let Some(pattern) = parse_delimited_pattern(raw) else {
                editor.set_status(if cmd.name == "lgrep" {
                    "lgrep: expected /pattern/"
                } else {
                    "lvimgrep: expected /pattern/"
                });
                return;
            };
            let n = editor.location_list_build_from_current_buffer(&pattern);
            if n == 0 {
                editor.set_status(format!("{}: no matches for {pattern}", cmd.name));
            } else {
                let _ = editor.location_jump_current();
                editor.set_status(format!("{}: {n} matches", cmd.name));
            }
        }
        "copen" => {
            if editor.quickfix_open() {
                editor.set_status(format!(
                    "quickfix {}/{}",
                    editor.quickfix_current_index_1based().unwrap_or(0),
                    editor.quickfix_len()
                ));
            } else {
                editor.set_status("quickfix empty");
            }
        }
        "cclose" => {
            editor.quickfix_close();
            editor.set_status("quickfix closed");
        }
        "cnext" | "cn" => {
            if editor.quickfix_next() {
                editor.set_status(format!(
                    "qf {}/{} {}",
                    editor.quickfix_current_index_1based().unwrap_or(0),
                    editor.quickfix_len(),
                    editor.current_buffer().display_name()
                ));
            } else {
                editor.set_status("quickfix empty");
            }
        }
        "cprev" | "cp" => {
            if editor.quickfix_prev() {
                editor.set_status(format!(
                    "qf {}/{} {}",
                    editor.quickfix_current_index_1based().unwrap_or(0),
                    editor.quickfix_len(),
                    editor.current_buffer().display_name()
                ));
            } else {
                editor.set_status("quickfix empty");
            }
        }
        "lopen" => {
            if editor.location_open() {
                editor.set_status(format!(
                    "loc {}/{}",
                    editor.location_current_index_1based().unwrap_or(0),
                    editor.location_len()
                ));
            } else {
                editor.set_status("location list empty");
            }
        }
        "lclose" => {
            editor.location_close();
            editor.set_status("location list closed");
        }
        "lnext" | "ln" => {
            if editor.location_next() {
                editor.set_status(format!(
                    "loc {}/{} {}",
                    editor.location_current_index_1based().unwrap_or(0),
                    editor.location_len(),
                    editor.current_buffer().display_name()
                ));
            } else {
                editor.set_status("location list empty");
            }
        }
        "lprev" | "lp" => {
            if editor.location_prev() {
                editor.set_status(format!(
                    "loc {}/{} {}",
                    editor.location_current_index_1based().unwrap_or(0),
                    editor.location_len(),
                    editor.current_buffer().display_name()
                ));
            } else {
                editor.set_status("location list empty");
            }
        }
        "make" => {
            let args = if cmd.args.is_empty() {
                String::new()
            } else {
                format!(" {}", cmd.args.join(" "))
            };
            editor.set_status(format!(
                "make: placeholder (not implemented yet; use :! make{args} for now)"
            ));
        }
        "cfile" => {
            let path = cmd.args.first().map(String::as_str).unwrap_or("[current]");
            editor.set_status(format!(
                "cfile: placeholder (not implemented yet; target {path})"
            ));
        }
        "!" => {
            let shell = cmd.args.first().map(|s| s.as_str()).unwrap_or("").trim();
            if shell.is_empty() {
                editor.set_status("shell: empty command");
                return;
            }
            match execute_shell_command(shell) {
                Ok(status) => editor.set_status(status),
                Err(err) => editor.set_status(format!("shell error: {err}")),
            }
        }
        _ => editor.set_status(format!("not an editor command: {}", cmd.name)),
    }
}

pub fn complete_ex_command(input: &str) -> Option<String> {
    let trimmed = input.trim_start();
    if trimmed.contains(char::is_whitespace) {
        return None;
    }
    let prefix = trimmed;
    if prefix.is_empty() {
        return None;
    }
    let names = [
        "w", "write", "wa", "wall", "q", "quit", "qa", "qall", "wq", "wqa", "wqall", "x", "xit", "xa", "xall",
        "e", "edit", "help", "command", "commands", "set", "setlocal",
        "setglobal", "noh", "nohlsearch", "ls", "buffers", "bnext", "bn", "bprev", "bp", "buffer", "b", "bdelete",
        "bd", "close", "only", "wincmd", "split", "vsplit", "tabs", "tabnew", "tabnext", "tabn", "tabprev", "tabp", "tabfirst", "tabfir", "tabrewind", "tabr", "tablast", "tabl",
        "tabclose", "tabonly", "tabmove", "marks", "jumps", "registers", "reg", "vimgrep", "grep", "lvimgrep", "lgrep", "copen",
        "cclose", "cnext", "cn", "cprev", "cp", "cfile", "make", "lopen", "lclose", "lnext", "ln", "lprev", "lp",
    ];
    names
        .iter()
        .copied()
        .find(|name| name.starts_with(prefix))
        .map(ToString::to_string)
}

pub fn complete_ex_input(input: &str) -> Option<String> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains(char::is_whitespace) {
        return complete_ex_command(trimmed);
    }

    let mut parts = trimmed.split_whitespace().collect::<Vec<_>>();
    if parts.is_empty() {
        return None;
    }
    let cmd = parts[0];
    if !matches!(cmd, "set" | "setlocal" | "setglobal") {
        return None;
    }
    let last = parts.pop().unwrap_or("");
    let options = [
        "all",
        "wrap",
        "nowrap",
        "nu",
        "nonu",
        "number",
        "nonumber",
        "rnu",
        "nornu",
        "relativenumber",
        "norelativenumber",
        "ic",
        "noic",
        "ignorecase",
        "noignorecase",
        "scs",
        "noscs",
        "smartcase",
        "nosmartcase",
        "hls",
        "nohls",
        "hlsearch",
        "nohlsearch",
        "ts=",
        "tabstop=",
        "ft=",
        "filetype=",
    ];
    let completion = options.iter().find(|opt| opt.starts_with(last))?;
    let mut out = String::new();
    out.push_str(cmd);
    if parts.len() > 1 {
        out.push(' ');
        out.push_str(&parts[1..].join(" "));
    }
    out.push(' ');
    out.push_str(completion);
    Some(out)
}

fn execute_set(editor: &mut Editor, args: &[String]) {
    if args.is_empty() {
        editor.set_status(format_set_summary(editor));
        return;
    }
    let mut changed = false;
    for arg in args {
        match arg.as_str() {
            "all" => {
                editor.set_status(format_set_summary(editor));
                return;
            }
            "wrap" => {
                editor.set_current_wrap(true);
                changed = true;
            }
            "nu" | "number" => {
                editor.set_current_number(true);
                changed = true;
            }
            "nonu" | "nonumber" => {
                editor.set_current_number(false);
                changed = true;
            }
            "rnu" | "relativenumber" => {
                editor.set_current_relativenumber(true);
                changed = true;
            }
            "nornu" | "norelativenumber" => {
                editor.set_current_relativenumber(false);
                changed = true;
            }
            "ic" | "ignorecase" => {
                editor.set_ignorecase(true);
                changed = true;
            }
            "noic" | "noignorecase" => {
                editor.set_ignorecase(false);
                changed = true;
            }
            "scs" | "smartcase" => {
                editor.set_smartcase(true);
                changed = true;
            }
            "noscs" | "nosmartcase" => {
                editor.set_smartcase(false);
                changed = true;
            }
            "hls" | "hlsearch" => {
                editor.set_hlsearch(true);
                changed = true;
            }
            "nohls" | "nohlsearch" => {
                editor.set_hlsearch(false);
                changed = true;
            }
            "nowrap" => {
                editor.set_current_wrap(false);
                changed = true;
            }
            _ if arg.starts_with("tabstop=") || arg.starts_with("ts=") => {
                let Some((_, rhs)) = arg.split_once('=') else {
                    editor.set_status("invalid tabstop");
                    return;
                };
                let Ok(v) = rhs.parse::<usize>() else {
                    editor.set_status("invalid tabstop");
                    return;
                };
                editor.set_current_tabstop(v.max(1));
                changed = true;
            }
            _ if arg.starts_with("filetype=") || arg.starts_with("ft=") => {
                let Some((_, rhs)) = arg.split_once('=') else {
                    editor.set_status("invalid filetype");
                    return;
                };
                editor.set_current_filetype(rhs.to_string());
                changed = true;
            }
            _ => {
                editor.set_status(format!("unsupported option in prototype: {arg}"));
                return;
            }
        }
    }
    if changed {
        editor.set_status(format_set_summary(editor));
    }
}

fn format_set_summary(editor: &Editor) -> String {
    format!(
        "wrap={} number={} relativenumber={} ignorecase={} smartcase={} hlsearch={} tabstop={} filetype={}",
        if editor.current_wrap() { "on" } else { "off" },
        if editor.current_number() { "on" } else { "off" },
        if editor.current_relativenumber() { "on" } else { "off" },
        if editor.ignorecase() { "on" } else { "off" },
        if editor.smartcase() { "on" } else { "off" },
        if editor.hlsearch() { "on" } else { "off" },
        editor.current_tabstop(),
        editor.current_filetype()
    )
}

fn allow_abandon_current_buffer(editor: &mut Editor, bang: bool) -> bool {
    if editor.current_buffer().modified && !bang {
        editor.set_status("E37: No write since last change (add ! to override)");
        false
    } else {
        true
    }
}

fn any_modified_buffers(editor: &Editor) -> bool {
    editor.buffers.iter().any(|b| b.modified)
}

fn is_builtin_ex_command_name(name: &str) -> bool {
    matches!(
        name,
        "w"
            | "write"
            | "wa"
            | "wall"
            | "q"
            | "quit"
            | "qa"
            | "qall"
            | "wq"
            | "wqa"
            | "wqall"
            | "x"
            | "xit"
            | "xa"
            | "xall"
            | "e"
            | "edit"
            | "help"
            | "command"
            | "commands"
            | "set"
            | "se"
            | "setlocal"
            | "setglobal"
            | "noh"
            | "nohlsearch"
            | "ls"
            | "buffers"
            | "bnext"
            | "bn"
            | "bprev"
            | "bp"
            | "buffer"
            | "b"
            | "bdelete"
            | "bd"
            | "close"
            | "only"
            | "wincmd"
            | "split"
            | "vsplit"
            | "tabs"
            | "tabnew"
            | "tabnext"
            | "tabn"
            | "tabprev"
            | "tabp"
            | "tabfirst"
            | "tabfir"
            | "tabrewind"
            | "tabr"
            | "tablast"
            | "tabl"
            | "tabclose"
            | "tabonly"
            | "tabmove"
            | "marks"
            | "jumps"
            | "registers"
            | "reg"
            | "vimgrep"
            | "grep"
            | "lvimgrep"
            | "lgrep"
            | "copen"
            | "cclose"
            | "cnext"
            | "cn"
            | "cprev"
            | "cp"
            | "cfile"
            | "make"
            | "lopen"
            | "lclose"
            | "lnext"
            | "ln"
            | "lprev"
            | "lp"
            | "!"
    )
}

fn resolve_buffer_target_0based(editor: &Editor, arg: &str) -> Option<usize> {
    if arg == "#" {
        return editor.alternate_buffer_index();
    }
    if let Ok(idx1) = arg.parse::<usize>() {
        return idx1.checked_sub(1);
    }
    editor
        .buffers
        .iter()
        .enumerate()
        .find(|(_, b)| b.display_name() == arg)
        .map(|(i, _)| i)
}

fn parse_tabmove_target(editor: &Editor, arg: &str) -> Option<usize> {
    let cur = editor.current_tab_number();
    if let Some(rest) = arg.strip_prefix('+') {
        let n = if rest.is_empty() { 1 } else { rest.parse::<usize>().ok()? };
        return Some(cur.saturating_add(n));
    }
    if let Some(rest) = arg.strip_prefix('-') {
        let n = if rest.is_empty() { 1 } else { rest.parse::<usize>().ok()? };
        return Some(cur.saturating_sub(n).max(1));
    }
    arg.parse::<usize>().ok()
}

fn execute_shell_command(cmd: &str) -> std::io::Result<String> {
    #[cfg(windows)]
    let output = Command::new("cmd").args(["/C", cmd]).output()?;
    #[cfg(not(windows))]
    let output = Command::new("sh").args(["-lc", cmd]).output()?;

    let code = output.status.code().unwrap_or(-1);
    let mut text = String::new();
    if !output.stdout.is_empty() {
        text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    } else if !output.stderr.is_empty() {
        text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    }
    if text.is_empty() {
        return Ok(format!("shell exit {code}"));
    }
    let first_line = text.lines().next().unwrap_or("").trim();
    if first_line.is_empty() {
        Ok(format!("shell exit {code}"))
    } else {
        Ok(format!("shell exit {code}: {first_line}"))
    }
}

fn try_execute_substitute(editor: &mut Editor, input: &str) -> bool {
    let mut s = input.trim();
    if let Some(rest) = s.strip_prefix(':') {
        s = rest.trim_start();
    }
    let Some((range, body)) = split_substitute_head(s) else {
        return false;
    };
    match parse_substitute_body(body) {
        Ok((pattern, replacement, global)) => {
            let (start, end) = match resolve_substitute_range(editor, range) {
                Ok(v) => v,
                Err(err) => {
                    editor.set_status(format!("substitute range error: {err}"));
                    return true;
                }
            };
            match editor.substitute_current_buffer_range_literal(
                start,
                end,
                &pattern,
                &replacement,
                global,
            ) {
            Ok(n) => {
                if n == 0 {
                    editor.set_status(format!("substitute: no matches for {pattern}"));
                } else {
                    editor.set_status(format!("substitute: {n} replacements"));
                }
            }
            Err(err) => editor.set_status(format!("substitute error: {err}")),
            }
        }
        Err(err) => editor.set_status(format!("substitute parse error: {err}")),
    }
    true
}

fn split_substitute_head(s: &str) -> Option<(Option<&str>, &str)> {
    if let Some(rest) = s.strip_prefix("s") {
        if !starts_with_substitute_delimiter(rest) {
            return None;
        }
        return Some((None, rest));
    }
    if let Some(rest) = s.strip_prefix("%s") {
        if !starts_with_substitute_delimiter(rest) {
            return None;
        }
        return Some((Some("%"), rest));
    }
    let mut split = 0usize;
    for (idx, ch) in s.char_indices() {
        if matches!(ch, '0'..='9' | '.' | '$' | ',' | '%') {
            split = idx + ch.len_utf8();
            continue;
        }
        break;
    }
    if split == 0 || split >= s.len() {
        return None;
    }
    let (head, tail) = s.split_at(split);
    let rest = tail.strip_prefix('s')?;
    if !starts_with_substitute_delimiter(rest) {
        return None;
    }
    Some((Some(head), rest))
}

fn starts_with_substitute_delimiter(s: &str) -> bool {
    let Some(ch) = s.chars().next() else {
        return false;
    };
    !ch.is_alphanumeric() && !ch.is_whitespace()
}

fn parse_substitute_body(mut rest: &str) -> Result<(String, String, bool), String> {
    let delim = rest
        .chars()
        .next()
        .ok_or_else(|| "missing delimiter".to_string())?;
    if delim.is_alphanumeric() || delim.is_whitespace() {
        return Err("invalid delimiter".to_string());
    }
    rest = &rest[delim.len_utf8()..];
    let (pattern, used1) = parse_subst_field(rest, delim)?;
    rest = &rest[used1..];
    let (replacement, used2) = parse_subst_field(rest, delim)?;
    rest = &rest[used2..];
    let flags = rest.trim();
    let global = match flags {
        "" => false,
        "g" => true,
        _ => return Err(format!("unsupported flags: {flags}")),
    };
    Ok((pattern, replacement, global))
}

fn resolve_substitute_range(editor: &Editor, range: Option<&str>) -> Result<(usize, usize), String> {
    let line_count = editor.current_buffer().line_count();
    if line_count == 0 {
        return Ok((0, 0));
    }
    let last = line_count - 1;
    let cur = editor.current_window.cursor_y.min(last);
    let Some(spec) = range else {
        return Ok((cur, cur));
    };
    if spec == "%" {
        return Ok((0, last));
    }
    let mut parts = spec.split(',');
    let left = parts.next().unwrap_or("");
    let right = parts.next();
    if parts.next().is_some() {
        return Err("too many range separators".to_string());
    }
    let start = resolve_substitute_range_atom(left, cur, last)?;
    let end = if let Some(atom) = right {
        resolve_substitute_range_atom(atom, cur, last)?
    } else {
        start
    };
    if start > end {
        return Err("start > end".to_string());
    }
    Ok((start, end))
}

fn resolve_substitute_range_atom(atom: &str, cur: usize, last: usize) -> Result<usize, String> {
    match atom {
        "." => Ok(cur),
        "$" => Ok(last),
        "" => Err("empty range atom".to_string()),
        _ => {
            let n = atom
                .parse::<usize>()
                .map_err(|_| format!("unsupported range atom: {atom}"))?;
            if n == 0 {
                return Err("line numbers are 1-based".to_string());
            }
            let idx = n - 1;
            if idx > last {
                return Err(format!("line out of range: {n}"));
            }
            Ok(idx)
        }
    }
}

fn parse_subst_field(s: &str, delim: char) -> Result<(String, usize), String> {
    let mut out = String::new();
    let mut escaped = false;
    for (idx, ch) in s.char_indices() {
        if escaped {
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == delim {
            return Ok((out, idx + ch.len_utf8()));
        }
        out.push(ch);
    }
    Err("unterminated substitute field".to_string())
}

fn help_lines(topic: &str) -> Vec<String> {
    let mut lines = vec!["rustvim help (prototype)".to_string()];
    match topic {
        "" => {
            lines.push(String::new());
            lines.push("Topics:".to_string());
            for line in [
                "  :w, :wa, :q, :qa, :wq, :wqa, :x, :e",
                "  :ls, :buffers, :bnext, :bprev, :buffer, :bdelete",
                "  :split, :vsplit, :close, :only, :wincmd, :tabs, :tabnew, :tabnext, :tabprev, :tabfirst, :tablast, :tabrewind, :tabclose, :tabonly, :tabmove",
                "  :vimgrep/:grep, :copen, :cnext, :cprev, :cclose, :cfile",
                "  :lvimgrep/:lgrep, :lopen, :lnext, :lprev, :lclose",
                "  :make (placeholder), :!",
                "  :marks, :jumps, :registers, :set, :setlocal, :setglobal, :noh, :commands, :!",
            ] {
                lines.push(line.to_string());
            }
            lines.push(String::new());
            lines.push("Use :help {topic}".to_string());
        }
        "w" | "write" => lines.push(":w [path] write current buffer".to_string()),
        "command" => lines.push(":command[!] {Name} {rhs} define user Ex command; :command lists".to_string()),
        "wa" | "wall" => lines.push(":wa write all modified named buffers (minimal)".to_string()),
        "q" | "quit" => {
            lines.push(":q close window/tab/app (use ! to force if modified)".to_string())
        }
        "qa" | "qall" => lines.push(":qa quit app (use ! to force if modified buffers exist)".to_string()),
        "x" | "xit" | "wq" => lines.push(":x / :wq write current (if needed) and close".to_string()),
        "wqa" | "wqall" | "xa" | "xall" => {
            lines.push(":wqa write all modified named buffers and quit (minimal)".to_string())
        }
        "buffers" | "ls" => lines.push(":ls / :buffers list buffers (status)".to_string()),
        "split" => lines.push(":split horizontal split (minimal)".to_string()),
        "vsplit" => lines.push(":vsplit vertical split (minimal)".to_string()),
        "only" => lines.push(":only close other windows in current tab (minimal)".to_string()),
        "wincmd" => lines.push(":wincmd {char} run Ctrl-w {char} (minimal)".to_string()),
        "tab" | "tabs" | "tabnew" | "tabnext" | "tabprev" | "tabfirst" | "tablast" | "tabrewind" | "tabclose" | "tabonly" | "tabmove" => {
            lines.push(":tabs/:tabnew/:tabnext/:tabprev/:tabfirst/:tablast/:tabrewind/:tabclose/:tabonly/:tabmove tabs (minimal)".to_string())
        }
        "vimgrep" | "grep" | "quickfix" => {
            lines.push(":vimgrep /pat/ (or :grep /pat/) then :copen/:cnext/:cprev".to_string());
            lines.push("In [Quickfix List], move and press Enter to jump.".to_string());
        }
        "make" => lines.push(":make [args] placeholder (use :! make ... for now)".to_string()),
        "cfile" => lines.push(":cfile [file] placeholder (quickfix parse not implemented yet)".to_string()),
        "lvimgrep" | "lgrep" | "location" => {
            lines.push(":lvimgrep /pat/ (or :lgrep /pat/) then :lopen/:lnext/:lprev".to_string());
            lines.push("In [Location List], move and press Enter to jump.".to_string());
        }
        "marks" | "jumps" => lines.push(":marks / :jumps open list buffers (minimal)".to_string()),
        "registers" | "reg" => lines.push(":registers / :reg open register list buffer (minimal)".to_string()),
        "noh" | "nohlsearch" => lines.push(":noh clear hlsearch flag (minimal)".to_string()),
        "!" | "shell" => lines.push(":! {cmd} run shell command and show exit/output summary (minimal)".to_string()),
        "set" | "setlocal" | "setglobal" | "options" => lines.push(
            ":set wrap/nowrap number/nonumber relativenumber/norelativenumber (minimal)"
                .to_string(),
        ),
        _ => lines.push("help topic not found".to_string()),
    }
    lines
}

fn commands_lines() -> Vec<String> {
    let mut lines = vec!["Ex commands (prototype)".to_string(), String::new()];
    for line in [
        "w wa q qa wq wqa x xit xa xall e",
        "command commands close only wincmd tabclose tabonly tabmove",
        "help marks jumps registers reg noh nohlsearch !",
        "set setlocal setglobal",
        "ls buffers bnext bprev buffer bdelete",
        "split vsplit tabs tabnew tabnext tabprev tabfirst tablast tabrewind tabclose tabonly tabmove",
        "vimgrep grep lvimgrep lgrep copen cclose cnext cprev cfile make lopen lclose lnext lprev",
    ] {
        lines.push(line.to_string());
    }
    lines
}

fn parse_delimited_pattern(raw: &str) -> Option<String> {
    if raw.len() >= 2 && raw.starts_with('/') && raw.ends_with('/') {
        Some(raw[1..raw.len() - 1].to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{complete_ex_command, complete_ex_input, execute, parse};
    use crate::editor::Editor;
    use crate::keys::parse_key_stream;

    #[test]
    fn parse_bang_and_args() {
        let cmd = parse(":w! foo.txt").unwrap();
        assert_eq!(cmd.name, "w");
        assert!(cmd.bang);
        assert_eq!(cmd.args, vec!["foo.txt"]);
    }

    #[test]
    fn parse_shell_command_keeps_spaces() {
        let cmd = parse(":! echo hello world").unwrap();
        assert_eq!(cmd.name, "!");
        assert_eq!(cmd.args, vec![" echo hello world"]);
    }

    #[test]
    fn complete_ex_command_minimal() {
        assert_eq!(complete_ex_command("sp"), Some("split".to_string()));
        assert_eq!(complete_ex_command("tabs"), Some("tabs".to_string()));
        assert_eq!(complete_ex_command("tabn"), Some("tabnew".to_string()));
        assert_eq!(complete_ex_command("onl"), Some("only".to_string()));
        assert_eq!(complete_ex_command("wa"), Some("wa".to_string()));
        assert_eq!(complete_ex_command("qa"), Some("qa".to_string()));
        assert_eq!(complete_ex_command("noh"), Some("noh".to_string()));
        assert_eq!(complete_ex_command("tabf"), Some("tabfirst".to_string()));
        assert_eq!(complete_ex_command("tabr"), Some("tabrewind".to_string()));
        assert_eq!(complete_ex_command("winc"), Some("wincmd".to_string()));
        assert_eq!(complete_ex_command("comman"), Some("command".to_string()));
        assert_eq!(complete_ex_command("lgr"), Some("lgrep".to_string()));
        assert_eq!(complete_ex_command("mak"), Some("make".to_string()));
        assert_eq!(complete_ex_command("cfi"), Some("cfile".to_string()));
        assert_eq!(complete_ex_command("set number"), None);
    }

    #[test]
    fn complete_ex_input_set_options_minimal() {
        assert_eq!(complete_ex_input("sp"), Some("split".to_string()));
        assert_eq!(complete_ex_input("set nu"), Some("set nu".to_string()));
        assert_eq!(complete_ex_input("set ts"), Some("set ts=".to_string()));
        assert_eq!(
            complete_ex_input("setlocal nohl"),
            Some("setlocal nohls".to_string())
        );
        assert_eq!(
            complete_ex_input("set fi"),
            Some("set filetype=".to_string())
        );
        assert_eq!(complete_ex_input("buffer a"), None);
    }

    #[test]
    fn ex_buffer_commands_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();

        execute(&mut e, ":bprev");
        assert!(e.current_buffer().display_name().contains("a.txt"));

        execute(&mut e, ":bnext");
        assert!(e.current_buffer().display_name().contains("b.txt"));

        execute(&mut e, ":buffer 1");
        assert_eq!(e.current_buffer_index(), 0);

        execute(&mut e, ":buffer 2");
        execute(&mut e, ":buffer #");
        assert_eq!(e.current_buffer_index(), 0);

        execute(&mut e, ":bdelete");
        assert_eq!(e.buffer_count(), 2);

        execute(&mut e, ":ls");
        assert_eq!(e.current_buffer().display_name(), "[Buffers]");
        let all = (0..e.current_buffer().line_count())
            .filter_map(|i| e.current_buffer().line(i))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("a.txt"));
        assert!(all.contains("b.txt"));
        assert!(all.contains("#"));

        execute(&mut e, ":bdelete #");
        assert!(e.buffer_count() >= 1);
    }

    #[test]
    fn ex_buffers_buffer_enter_jump_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();
        execute(&mut e, ":buffers");
        assert_eq!(e.current_buffer().display_name(), "[Buffers]");
        e.feed_keys(&parse_key_stream("jj<CR>"));
        assert!(e.current_buffer().display_name().contains("a.txt"));
    }

    #[test]
    fn ex_buffer_switch_respects_bang_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();
        e.feed_keys(&parse_key_stream("iX<Esc>"));
        assert!(e.current_buffer().modified);

        execute(&mut e, ":bprev");
        assert!(e.status().contains("E37"));
        assert!(e.current_buffer().display_name().contains("b.txt"));

        execute(&mut e, ":bprev!");
        assert!(e.current_buffer().display_name().contains("a.txt"));
    }

    #[test]
    fn ex_bdelete_respects_bang_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();
        e.feed_keys(&parse_key_stream("iX<Esc>"));
        assert!(e.current_buffer().modified);

        execute(&mut e, ":bdelete");
        assert!(e.status().contains("E37"));
        assert_eq!(e.buffer_count(), 3);

        execute(&mut e, ":bdelete!");
        assert_eq!(e.buffer_count(), 2);
    }

    #[test]
    fn ex_edit_hash_uses_alternate_buffer_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();
        assert!(e.current_buffer().display_name().contains("b.txt"));
        execute(&mut e, ":e #");
        assert!(e.current_buffer().display_name().contains("a.txt"));
    }

    #[test]
    fn ex_split_and_tab_commands_minimal() {
        let mut e = Editor::new();
        execute(&mut e, ":split");
        assert_eq!(e.window_count(), 2);
        execute(&mut e, ":wincmd h");
        assert_eq!(e.current_window_number(), 1);
        execute(&mut e, ":wincmd l");
        assert_eq!(e.current_window_number(), 2);
        execute(&mut e, ":wincmd W");
        assert_eq!(e.current_window_number(), 1);
        execute(&mut e, ":wincmd =");
        assert!(e.status().contains("equalize"));
        execute(&mut e, ":vsplit");
        assert_eq!(e.window_count(), 3);

        execute(&mut e, ":tabnew");
        assert_eq!(e.tab_count(), 2);
        let tab_no = e.current_tab_number();
        execute(&mut e, ":tabprev");
        assert_ne!(e.current_tab_number(), tab_no);
        execute(&mut e, ":tabnext");
        assert_eq!(e.current_tab_number(), tab_no);

        execute(&mut e, ":tabfirst");
        assert_eq!(e.current_tab_number(), 1);
        execute(&mut e, ":tablast");
        assert_eq!(e.current_tab_number(), e.tab_count());
        execute(&mut e, ":tabnext 1");
        assert_eq!(e.current_tab_number(), 1);
        execute(&mut e, ":tabprev 2");
        assert_eq!(e.current_tab_number(), 1);
        execute(&mut e, ":tabrewind");
        assert_eq!(e.current_tab_number(), 1);

        execute(&mut e, ":tabs");
        assert_eq!(e.current_buffer().display_name(), "[Tabs]");
        assert!(e.current_buffer().line(0).unwrap_or("").contains("tabs"));
        e.feed_keys(&parse_key_stream("jj<CR>"));
        assert_eq!(e.current_tab_number(), 2);

        execute(&mut e, ":tablast");
        execute(&mut e, ":tabmove 1");
        assert_eq!(e.current_tab_number(), 1);
        assert_eq!(e.tab_count(), 2);
        execute(&mut e, ":tabmove 0");
        assert_eq!(e.current_tab_number(), 1);
        execute(&mut e, ":tabmove");
        assert_eq!(e.current_tab_number(), e.tab_count());
        execute(&mut e, ":tabmove -1");
        assert_eq!(e.current_tab_number(), 1);
        execute(&mut e, ":tabmove +1");
        assert_eq!(e.current_tab_number(), 2);

        execute(&mut e, ":tabclose 1");
        assert_eq!(e.tab_count(), 1);

        execute(&mut e, ":tabnew");
        execute(&mut e, ":tabnew");
        assert_eq!(e.tab_count(), 3);
        execute(&mut e, ":tabonly");
        assert_eq!(e.tab_count(), 1);
    }

    #[test]
    fn ex_grep_lgrep_aliases_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<CR>xyz abc<Esc>gg"));
        execute(&mut e, ":grep /abc/");
        assert!(e.status().contains("grep:"));
        assert!(e.quickfix_len() >= 2);

        execute(&mut e, ":lgrep /abc/");
        assert!(e.status().contains("lgrep:"));
        assert!(e.location_len() >= 2);
    }

    #[test]
    fn ex_make_cfile_placeholders_minimal() {
        let mut e = Editor::new();
        execute(&mut e, ":make test");
        assert!(e.status().contains("make: placeholder"));

        execute(&mut e, ":cfile errors.txt");
        assert!(e.status().contains("cfile: placeholder"));
        assert!(e.status().contains("errors.txt"));
    }

    #[test]
    fn ex_shell_bang_minimal() {
        let mut e = Editor::new();
        execute(&mut e, ":! printf shell_ok");
        assert!(e.status().contains("shell exit 0"));
        assert!(e.status().contains("shell_ok"));

        execute(&mut e, ":!");
        assert!(e.status().contains("empty command"));
    }

    #[test]
    fn ex_substitute_range_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia a<CR>a a<CR>a a<Esc>gg"));

        execute(&mut e, ":s/a/x/");
        assert_eq!(e.current_buffer().line(0), Some("x a"));
        assert_eq!(e.current_buffer().line(1), Some("a a"));

        execute(&mut e, ":2,3s/a/z/g");
        assert_eq!(e.current_buffer().line(0), Some("x a"));
        assert_eq!(e.current_buffer().line(1), Some("z z"));
        assert_eq!(e.current_buffer().line(2), Some("z z"));

        e.feed_keys(&parse_key_stream("ggjj"));
        execute(&mut e, ":.,$s/z/q/");
        assert_eq!(e.current_buffer().line(2), Some("q z"));
    }

    #[test]
    fn ex_substitute_invalid_range_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ia<Esc>"));
        execute(&mut e, ":0s/a/b/");
        assert!(e.status().contains("range"));
    }

    #[test]
    fn ex_set_short_names_and_all_minimal() {
        let mut e = Editor::new();
        execute(&mut e, ":set nu rnu ic scs hls ts=2 ft=rust");
        assert!(e.current_number());
        assert!(e.current_relativenumber());
        assert!(e.ignorecase());
        assert!(e.smartcase());
        assert!(e.hlsearch());
        assert_eq!(e.current_tabstop(), 2);
        assert_eq!(e.current_filetype(), "rust");

        execute(&mut e, ":set all");
        assert!(e.status().contains("number=on"));
        assert!(e.status().contains("tabstop=2"));
    }

    #[test]
    fn ex_command_define_list_and_execute_minimal() {
        let mut e = Editor::new();

        execute(&mut e, ":command B buffers");
        assert!(e.status().contains("command B buffers"));

        execute(&mut e, ":command");
        assert_eq!(e.current_buffer().display_name(), "[User Commands]");
        let all = (0..e.current_buffer().line_count())
            .filter_map(|i| e.current_buffer().line(i))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("B"));
        assert!(all.contains("buffers"));

        execute(&mut e, ":B");
        assert_eq!(e.current_buffer().display_name(), "[Buffers]");

        execute(&mut e, ":command!");
        assert!(e.status().contains("command"));
    }

    #[test]
    fn ex_command_recursion_guard_minimal() {
        let mut e = Editor::new();
        execute(&mut e, ":command X X");
        execute(&mut e, ":X");
        assert!(e.status().contains("recursion"));
    }

    #[test]
    fn ex_wq_closes_window_then_tab_then_app() {
        let p1 = std::env::temp_dir().join(format!("rustvim_wq_{}_1.txt", std::process::id()));
        let p2 = std::env::temp_dir().join(format!("rustvim_wq_{}_2.txt", std::process::id()));
        let _ = fs::remove_file(&p1);
        let _ = fs::remove_file(&p2);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ix<Esc>"));
        execute(&mut e, ":split");
        execute(&mut e, &format!(":wq {}", p1.display()));
        assert!(!e.should_quit());
        assert_eq!(e.window_count(), 1);

        let mut e = Editor::new();
        execute(&mut e, ":tabnew");
        e.feed_keys(&parse_key_stream("ix<Esc>"));
        execute(&mut e, &format!(":wq {}", p2.display()));
        assert!(!e.should_quit());
        assert_eq!(e.tab_count(), 1);

        let _ = fs::remove_file(p1);
        let _ = fs::remove_file(p2);
    }

    #[test]
    fn ex_bdelete_remaps_other_tabs_and_lists_minimal() {
        let mut e = Editor::new();
        e.open_in_new_buffer(PathBuf::from("a.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();
        e.open_in_new_buffer(PathBuf::from("c.txt")).unwrap();
        // Build a quickfix entry list that includes the soon-to-be-deleted buffer.
        execute(&mut e, ":buffer 3");
        e.feed_keys(&parse_key_stream("ggib-hit<Esc>"));
        execute(&mut e, ":vimgrep /b-hit/");
        assert!(e.quickfix_len() >= 1);

        execute(&mut e, ":tabnew");
        execute(&mut e, ":buffer 3");
        assert!(e.current_buffer().display_name().contains("b.txt"));
        execute(&mut e, ":tabprev");
        execute(&mut e, ":buffer 3");
        assert!(e.current_buffer().display_name().contains("b.txt"));

        execute(&mut e, ":bdelete!");
        assert_eq!(e.buffer_count(), 4);

        execute(&mut e, ":tabs");
        let tabs_dump = (0..e.current_buffer().line_count())
            .filter_map(|i| e.current_buffer().line(i))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!tabs_dump.contains("[missing]"));

        execute(&mut e, ":tabnext");
        assert_ne!(e.current_buffer().display_name(), "[missing]");

        assert_eq!(e.quickfix_len(), 0);
        execute(&mut e, ":copen");
        assert!(e.status().contains("quickfix empty"));
    }

    #[test]
    fn ex_only_qa_wa_x_minimal() {
        let mut e = Editor::new();
        execute(&mut e, ":split");
        assert_eq!(e.window_count(), 2);
        execute(&mut e, ":only");
        assert_eq!(e.window_count(), 1);

        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ix<Esc>"));
        execute(&mut e, ":qa");
        assert!(e.status().contains("E37"));
        assert!(!e.should_quit());
        execute(&mut e, ":qa!");
        assert!(e.should_quit());

        let p1 = std::env::temp_dir().join(format!("rustvim_wa_{}_1.txt", std::process::id()));
        let p2 = std::env::temp_dir().join(format!("rustvim_wa_{}_2.txt", std::process::id()));
        let _ = fs::remove_file(&p1);
        let _ = fs::remove_file(&p2);
        let mut e = Editor::new();
        e.open_in_new_buffer(p1.clone()).unwrap();
        e.feed_keys(&parse_key_stream("iA<Esc>"));
        e.open_in_new_buffer(p2.clone()).unwrap();
        e.feed_keys(&parse_key_stream("iB<Esc>"));
        execute(&mut e, ":wa");
        assert!(e.status().contains("write all"));
        assert_eq!(fs::read_to_string(&p1).ok().as_deref(), Some("A"));
        assert_eq!(fs::read_to_string(&p2).ok().as_deref(), Some("B"));
        let _ = fs::remove_file(&p1);
        let _ = fs::remove_file(&p2);

        let px = std::env::temp_dir().join(format!("rustvim_x_{}_1.txt", std::process::id()));
        let _ = fs::remove_file(&px);
        let mut e = Editor::new();
        e.open_in_new_buffer(px.clone()).unwrap();
        e.feed_keys(&parse_key_stream("ihello<Esc>"));
        execute(&mut e, ":x");
        assert!(e.should_quit());
        assert_eq!(fs::read_to_string(&px).ok().as_deref(), Some("hello"));
        let _ = fs::remove_file(px);
    }

    #[test]
    fn q_closes_window_then_tab_then_app() {
        let mut e = Editor::new();
        execute(&mut e, ":split");
        execute(&mut e, ":q");
        assert!(!e.should_quit());
        assert_eq!(e.window_count(), 1);

        execute(&mut e, ":tabnew");
        execute(&mut e, ":q");
        assert!(!e.should_quit());
        assert_eq!(e.tab_count(), 1);

        execute(&mut e, ":q");
        assert!(e.should_quit());
    }

    #[test]
    fn ex_close_tabclose_marks_jumps() {
        let mut e = Editor::new();
        execute(&mut e, ":split");
        execute(&mut e, ":close");
        assert_eq!(e.window_count(), 1);

        execute(&mut e, ":tabnew");
        execute(&mut e, ":tabclose");
        assert_eq!(e.tab_count(), 1);

        e.feed_keys(&parse_key_stream("iabc<Esc>0maG"));
        execute(&mut e, ":marks");
        assert_eq!(e.current_buffer().display_name(), "[Marks]");
        assert!(e.current_buffer().line(1).unwrap_or("").contains("a"));
        execute(&mut e, ":jumps");
        assert_eq!(e.current_buffer().display_name(), "[Jumps]");
        assert!(e.current_buffer().line(0).unwrap_or("").contains("jumps"));
    }

    #[test]
    fn ex_help_and_commands() {
        let mut e = Editor::new();
        execute(&mut e, ":commands");
        assert_eq!(e.current_buffer().display_name(), "[Commands]");
        assert!(e.current_buffer().line(5).unwrap_or("").contains("set"));
        execute(&mut e, ":help split");
        assert_eq!(e.current_buffer().display_name(), "[Help]");
        assert!(e.current_buffer().line(1).unwrap_or("").contains(":split"));
    }

    #[test]
    fn ex_registers_buffer_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("iabc<Esc>\"ayyqajq"));
        execute(&mut e, ":registers");
        assert_eq!(e.current_buffer().display_name(), "[Registers]");
        assert!(e.current_buffer().line(0).unwrap_or("").contains("registers"));
        let all = (0..e.current_buffer().line_count())
            .filter_map(|i| e.current_buffer().line(i))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("named registers"));
        assert!(all.contains(" a "));
        assert!(all.contains("macros"));
    }

    #[test]
    fn ex_quickfix_vimgrep_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ialpha foo<Esc>"));
        e.open_in_new_buffer(PathBuf::from("b.txt")).unwrap();
        e.feed_keys(&parse_key_stream("ifoo beta foo<Esc>"));

        execute(&mut e, ":vimgrep /foo/");
        assert!(e.status().contains("matches"));
        assert_eq!(e.quickfix_len(), 3);

        execute(&mut e, ":copen");
        assert_eq!(e.current_buffer().display_name(), "[Quickfix List]");
        assert!(e.current_buffer().line(1).unwrap_or("").contains("foo"));
        assert_eq!(e.window_count(), 2);

        execute(&mut e, ":copen");
        assert_eq!(e.window_count(), 2);

        let first = e.quickfix_current_index_1based().unwrap();
        execute(&mut e, ":cnext");
        assert_ne!(e.quickfix_current_index_1based().unwrap(), first);

        execute(&mut e, ":cprev");
        assert_eq!(e.quickfix_current_index_1based().unwrap(), first);

        execute(&mut e, ":copen");
        e.feed_keys(&parse_key_stream("j<CR>"));
        assert_ne!(e.current_buffer().display_name(), "[Quickfix List]");

        execute(&mut e, ":cclose");
        assert_eq!(e.window_count(), 1);
    }

    #[test]
    fn ex_location_list_lvimgrep_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ifoo x foo y<Esc>"));

        execute(&mut e, ":lvimgrep /foo/");
        assert!(e.status().contains("matches"));
        assert_eq!(e.location_len(), 2);

        execute(&mut e, ":lopen");
        assert_eq!(e.current_buffer().display_name(), "[Location List]");
        assert!(e.current_buffer().line(1).unwrap_or("").contains("foo"));
        assert_eq!(e.window_count(), 2);

        execute(&mut e, ":lopen");
        assert_eq!(e.window_count(), 2);

        let first = e.location_current_index_1based().unwrap();
        execute(&mut e, ":lnext");
        assert_ne!(e.location_current_index_1based().unwrap(), first);
        execute(&mut e, ":lprev");
        assert_eq!(e.location_current_index_1based().unwrap(), first);

        execute(&mut e, ":lopen");
        e.feed_keys(&parse_key_stream("j<CR>"));
        assert_ne!(e.current_buffer().display_name(), "[Location List]");

        execute(&mut e, ":lclose");
        assert_eq!(e.window_count(), 1);
    }

    #[test]
    fn ex_set_wrap_nowrap() {
        let mut e = Editor::new();
        execute(&mut e, ":set wrap");
        assert!(e.current_wrap());
        assert!(e.status().contains("wrap=on"));
        execute(&mut e, ":set nowrap");
        assert!(!e.current_wrap());
        assert!(e.status().contains("wrap=off"));

        execute(&mut e, ":set number relativenumber");
        assert!(e.current_number());
        assert!(e.current_relativenumber());
        assert!(e.status().contains("number=on"));
        assert!(e.status().contains("relativenumber=on"));

        execute(&mut e, ":set nonumber norelativenumber");
        assert!(!e.current_number());
        assert!(!e.current_relativenumber());

        execute(&mut e, ":setlocal wrap");
        assert!(e.current_wrap());

        execute(&mut e, ":set ignorecase smartcase hlsearch");
        assert!(e.ignorecase());
        assert!(e.smartcase());
        assert!(e.hlsearch());
        assert!(e.status().contains("ignorecase=on"));
        execute(&mut e, ":noh");
        assert!(!e.hlsearch());
        assert!(e.status().contains("nohlsearch"));

        execute(&mut e, ":set tabstop=2");
        assert_eq!(e.current_tabstop(), 2);
        assert!(e.status().contains("tabstop=2"));

        e.open_in_new_buffer(PathBuf::from("sample.rs")).unwrap();
        assert_eq!(e.current_filetype(), "rust");
        execute(&mut e, ":set filetype=text");
        assert_eq!(e.current_filetype(), "text");
        assert!(e.status().contains("filetype=text"));

        execute(&mut e, ":setglobal wrap");
        assert!(e.status().contains("not implemented"));
    }

    #[test]
    fn ex_percent_substitute_minimal() {
        let mut e = Editor::new();
        e.feed_keys(&parse_key_stream("ifoo bar foo<CR>foo<Esc>"));

        execute(&mut e, ":%s/foo/X/");
        assert_eq!(e.current_buffer().line(0), Some("X bar foo"));
        assert_eq!(e.current_buffer().line(1), Some("X"));
        assert!(e.status().contains("replacements"));

        execute(&mut e, ":%s/foo/Y/g");
        assert_eq!(e.current_buffer().line(0), Some("X bar Y"));
        assert_eq!(e.current_buffer().line(1), Some("X"));

        e.feed_keys(&parse_key_stream("u"));
        assert_eq!(e.current_buffer().line(0), Some("X bar foo"));
    }
}
