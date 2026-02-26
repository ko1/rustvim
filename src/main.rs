use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use rustvim::editor::Editor;
use rustvim::ex;
use rustvim::keys::parse_key_stream;
use rustvim::tui;

#[derive(Debug, Default)]
struct CliOptions {
    file: Option<PathBuf>,
    force_repl: bool,
    force_tui: bool,
    clean: bool,
    init_override: Option<Option<PathBuf>>,
    notices: Vec<String>,
}

fn print_help() {
    println!("rustvim (prototype)");
    println!("line-based REPL for the editor core");
    println!();
    println!("Meta commands:");
    println!("  .help           show this help");
    println!("  .quit           quit REPL immediately");
    println!("  .show           redraw current state");
    println!("  .keys <keys>    feed key stream (supports <Esc>, <CR>, <BS>)");
    println!("  .ex <cmd>       execute Ex command directly (e.g. .ex w)");
    println!();
    println!("Shortcuts:");
    println!("  if a line starts with ':' it executes as Ex directly");
    println!("  otherwise the line is treated as key input");
    println!();
    println!("Examples:");
    println!("  iHello<Esc>");
    println!("  osecond line<Esc>");
    println!("  :w");
    println!("  gg0i// <Esc>");
}

fn print_cli_help(program: &str) {
    println!("Usage: {program} [--repl|--tui] [--clean] [-u {{path|NONE}}] [-S [session]] [-q errorfile] [-d] [FILE]");
    println!();
    println!("Default: raw-mode TUI (when stdin/stdout are terminals)");
    println!("Fallback / explicit: --repl (line-based prototype REPL)");
    println!("Force TUI attempt: --tui (useful for debugging terminal detection)");
    println!("CLI compatibility placeholders accepted (not fully implemented): --clean, -u, -S, -q, -d");
    println!("See docs/spec.md and docs/todo.md for current scope.");
}

fn parse_cli_args<I>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = String>,
{
    let mut args = args.into_iter().peekable();
    let mut out = CliOptions::default();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--repl" => out.force_repl = true,
            "--tui" => out.force_tui = true,
            "--clean" => {
                out.clean = true;
                out.notices
                    .push("note: --clean enabled (skipping init file loading)".to_string());
            }
            "-d" => out
                .notices
                .push("note: -d accepted as placeholder (diff mode not implemented)".to_string()),
            "-u" => {
                let Some(path) = args.next() else {
                    return Err("missing argument for -u".to_string());
                };
                if path == "NONE" {
                    out.init_override = Some(None);
                    out.notices
                        .push("note: -u NONE (disable init file loading)".to_string());
                } else {
                    out.init_override = Some(Some(PathBuf::from(&path)));
                    out.notices.push(format!("note: -u {path} (init file override)"));
                }
            }
            "-S" => {
                let session = if args
                    .peek()
                    .map(|next| !next.starts_with('-'))
                    .unwrap_or(false)
                {
                    args.next().unwrap_or_else(|| String::from("[default]"))
                } else {
                    String::from("[default]")
                };
                out.notices.push(format!(
                    "note: -S {session} accepted as placeholder (session loading not implemented)"
                ));
            }
            "-q" => {
                let Some(path) = args.next() else {
                    return Err("missing argument for -q".to_string());
                };
                out.notices.push(format!(
                    "note: -q {path} accepted as placeholder (quickfix errorfile startup not implemented)"
                ));
            }
            _ if arg.starts_with('-') => {
                return Err(format!(
                    "unsupported option: {arg}\nThis prototype supports: --help, --version, --repl, --tui, --clean, -u, -S, -q, -d, [FILE]"
                ));
            }
            _ => {
                out.file = Some(PathBuf::from(arg));
                if let Some(extra) = args.next() {
                    return Err(format!("extra argument not supported in prototype: {extra}"));
                }
            }
        }
    }

    Ok(out)
}

fn default_init_path() -> Option<PathBuf> {
    let home = env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config/rustvim/init.ex"))
}

fn apply_init_source(editor: &mut Editor, src: &str) -> usize {
    let mut n = 0usize;
    for raw in src.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('"') || line.starts_with('#') {
            continue;
        }
        if line.starts_with(':') {
            ex::execute(editor, line);
        } else {
            ex::execute(editor, &format!(":{line}"));
        }
        n += 1;
    }
    n
}

fn maybe_load_init(editor: &mut Editor, opts: &CliOptions) -> io::Result<()> {
    if opts.clean {
        return Ok(());
    }
    let path = match &opts.init_override {
        Some(None) => return Ok(()),
        Some(Some(path)) => path.clone(),
        None => match default_init_path() {
            Some(path) => path,
            None => return Ok(()),
        },
    };
    let src = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err),
    };
    let count = apply_init_source(editor, &src);
    eprintln!("loaded init: {} ({} commands)", path.display(), count);
    Ok(())
}

fn main() -> io::Result<()> {
    let raw_args = env::args().skip(1).collect::<Vec<_>>();
    if raw_args.iter().any(|a| a == "--help" || a == "-h") {
        print_cli_help("rustvim");
        return Ok(());
    }
    if raw_args.iter().any(|a| a == "--version" || a == "-V") {
        println!("rustvim 0.1.0");
        return Ok(());
    }
    let opts = match parse_cli_args(raw_args) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return Ok(());
        }
    };
    for note in &opts.notices {
        eprintln!("{note}");
    }

    let mut editor = if let Some(path) = opts.file.clone() {
        Editor::open_or_new(path)?
    } else {
        Editor::new()
    };
    if let Err(err) = maybe_load_init(&mut editor, &opts) {
        eprintln!("init load error: {err}");
    }

    let stdin_tty = io::stdin().is_terminal();
    let stdout_tty = io::stdout().is_terminal();
    let try_tui = !opts.force_repl && (opts.force_tui || (stdin_tty && stdout_tty));

    if try_tui {
        if let Err(err) = tui::run(&mut editor) {
            eprintln!("tui error: {err}");
            eprintln!("falling back to REPL. use --repl to start it directly.");
        } else {
            return Ok(());
        }
    } else if !opts.force_repl {
        eprintln!(
            "TUI disabled: stdin_tty={stdin_tty}, stdout_tty={stdout_tty}. Falling back to REPL."
        );
        eprintln!("If you expected TUI, run in a real terminal or try `--tui` to debug.");
    }

    println!("rustvim prototype REPL");
    println!("Type .help for usage.");

    let stdin = io::stdin();
    loop {
        println!();
        println!("{}", editor.snapshot(12));
        if editor.should_quit() {
            break;
        }

        print!("{}> ", editor.repl_prompt());
        io::stdout().flush()?;

        let mut line = String::new();
        if stdin.read_line(&mut line)? == 0 {
            break;
        }
        while matches!(line.chars().last(), Some('\n' | '\r')) {
            line.pop();
        }

        if line.is_empty() {
            continue;
        }
        if line == ".quit" {
            break;
        }
        if line == ".help" {
            print_help();
            continue;
        }
        if line == ".show" {
            continue;
        }
        if let Some(rest) = line.strip_prefix(".keys ") {
            editor.feed_keys(&parse_key_stream(rest));
            continue;
        }
        if let Some(rest) = line.strip_prefix(".ex ") {
            ex::execute(&mut editor, rest);
            continue;
        }
        if line.starts_with(':') {
            ex::execute(&mut editor, &line);
            continue;
        }

        editor.feed_keys(&parse_key_stream(&line));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{apply_init_source, parse_cli_args};
    use rustvim::editor::Editor;

    #[test]
    fn parse_cli_placeholders_minimal() {
        let opts = parse_cli_args(vec![
            "--clean".to_string(),
            "-u".to_string(),
            "NONE".to_string(),
            "-S".to_string(),
            "sess.vim".to_string(),
            "-q".to_string(),
            "errors.txt".to_string(),
            "-d".to_string(),
            "file.txt".to_string(),
        ])
        .unwrap();
        assert!(opts.file.as_deref().map(|p| p.to_string_lossy()) == Some("file.txt".into()));
        assert!(opts.clean);
        assert!(opts.notices.iter().any(|s| s.contains("--clean")));
        assert_eq!(opts.init_override, Some(None));
        assert!(opts.notices.iter().any(|s| s.contains("-S sess.vim")));
        assert!(opts.notices.iter().any(|s| s.contains("-q errors.txt")));
        assert!(opts.notices.iter().any(|s| s.contains("-d")));
    }

    #[test]
    fn parse_cli_missing_option_arg_errors() {
        assert!(parse_cli_args(vec!["-u".to_string()]).is_err());
        assert!(parse_cli_args(vec!["-q".to_string()]).is_err());
    }

    #[test]
    fn parse_cli_s_optional_arg_does_not_consume_next_option() {
        let opts = parse_cli_args(vec!["-S".to_string(), "--repl".to_string()]).unwrap();
        assert!(opts.force_repl);
        assert!(opts.notices.iter().any(|s| s.contains("-S [default]")));
    }

    #[test]
    fn apply_init_source_executes_ex_lines_minimal() {
        let mut e = Editor::new();
        let n = apply_init_source(
            &mut e,
            r#"
              " comment
              set nu
              :set ts=2
              # comment
            "#,
        );
        assert_eq!(n, 2);
        assert!(e.current_number());
        assert_eq!(e.current_tabstop(), 2);
    }
}
