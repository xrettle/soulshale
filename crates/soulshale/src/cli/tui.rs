//! Interactive two-pane monospace terminal TUI for Soulshale.
//!
//! Uses raw mode via `nix::sys::termios` with a `Drop` guard on Unix so the
//! terminal is always restored cleanly on `Ctrl+Q`, `Ctrl+C`, normal exit, and
//! panic. Falls back to a plain line prompt when stdin/stdout is not a TTY or
//! on platforms without Unix raw mode.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, BufRead as _, IsTerminal as _, Write as _};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::address::{address_label, copy_to_clipboard, detect_lan_ip, format_join_addr};
use super::client::{self, ServerState};
use super::settings::{
    self, ApplyMode, SettingKey, classify_apply_mode, current_value, read_properties_map,
    update_properties_atomic, validate_setting,
};

// Semantic ANSI color codes (no rounded chrome, no emojis).
const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2;37m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const RED: &str = "\x1b[31m";
const SEL_BG: &str = "\x1b[44;37;1m";

const MAX_LOG_LINES: usize = 200;
const MAX_HISTORY: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Settings,
    Console,
}

#[derive(Clone, Debug)]
struct LogEntry {
    time: String,
    tag: String,
    text: String,
    color: &'static str,
}

struct App {
    dir: std::path::PathBuf,
    socket: Option<std::path::PathBuf>,
    server_name: String,
    state: ServerState,
    props: BTreeMap<String, String>,
    /// Original value before editing while the server is running (for `(was X)` display).
    pending: BTreeMap<SettingKey, (String, String)>,
    logs: VecDeque<LogEntry>,
    focus: Focus,
    selected: usize,
    input: String,
    history: Vec<String>,
    history_idx: Option<usize>,
    copied_until: Option<Instant>,
    last_poll: Instant,
    should_quit: bool,
    status_note: Option<(String, &'static str)>,
}

impl App {
    fn new(dir: &Path) -> Self {
        let socket = client::resolve_socket_path(dir);
        let props = read_properties_map(dir);
        let state = client::fetch_state(socket.as_deref());
        let server_name = props
            .get("motd")
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| "Soulshale Server".to_owned());

        let mut logs = VecDeque::with_capacity(MAX_LOG_LINES);
        let initial_lines = socket
            .as_deref()
            .and_then(|s| client::log_tail(s, 40).ok())
            .unwrap_or_else(|| client::file_log_tail(dir, 40));

        if initial_lines.is_empty() {
            let ip = detect_lan_ip();
            let port = parse_port(&props);
            let addr = format_join_addr(ip, port);
            logs.push_back(LogEntry {
                time: now_hms(),
                tag: if state.running { "READY" } else { "INFO" }.to_owned(),
                text: format!("Join addr: {addr} ({})", address_label(ip)),
                color: if state.running { GREEN } else { CYAN },
            });
            logs.push_back(LogEntry {
                time: now_hms(),
                tag: "INFO".to_owned(),
                text: format!(
                    "online-mode={}  allow-cheats={}",
                    current_value(&props, SettingKey::OnlineMode),
                    current_value(&props, SettingKey::AllowCheats),
                ),
                color: CYAN,
            });
        } else {
            for line in initial_lines {
                logs.push_back(parse_log_line(&line));
            }
        }

        Self {
            dir: dir.to_path_buf(),
            socket,
            server_name,
            state,
            props,
            pending: BTreeMap::new(),
            logs,
            focus: Focus::Settings,
            selected: 0,
            input: String::new(),
            history: Vec::new(),
            history_idx: None,
            copied_until: None,
            last_poll: Instant::now(),
            should_quit: false,
            status_note: None,
        }
    }

    fn push_log(&mut self, tag: &str, text: impl Into<String>, color: &'static str) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(LogEntry {
            time: now_hms(),
            tag: tag.to_owned(),
            text: text.into(),
            color,
        });
    }

    fn join_addr(&self) -> (String, &'static str) {
        let ip = detect_lan_ip();
        let port = parse_port(&self.props);
        (format_join_addr(ip, port), address_label(ip))
    }

    fn refresh_state(&mut self) {
        if self.socket.is_none() {
            self.socket = client::resolve_socket_path(&self.dir);
        }
        self.state = client::fetch_state(self.socket.as_deref());
        self.last_poll = Instant::now();
    }

    fn adjust_selected(&mut self, delta: i32) {
        let Some(&key) = SettingKey::ALL.get(self.selected) else {
            return;
        };
        let old_val = current_value(&self.props, key);
        let Some(new_val) = key.cycle(&old_val, delta) else {
            self.status_note = Some((
                format!(
                    "{} is free text; use `soulshale set {}=<value>`",
                    key.label(),
                    key.property_key()
                ),
                DIM,
            ));
            return;
        };
        if new_val == old_val {
            return;
        }
        let validated = match validate_setting(key, &new_val) {
            Ok(v) => v,
            Err(e) => {
                self.push_log("ERR", e, RED);
                return;
            }
        };

        let mut updates = BTreeMap::new();
        updates.insert(key.property_key().to_owned(), validated.clone());
        let path = self.dir.join(soulshale_config::PROPERTIES_FILE);
        if let Err(e) = update_properties_atomic(&path, &updates) {
            self.push_log("ERR", e, RED);
            return;
        }
        self.props
            .insert(key.property_key().to_owned(), validated.clone());

        if self.state.running {
            if let Some(cmd) = key.live_command(&validated)
                && let Some(sock) = self.socket.as_deref()
            {
                match client::run_command(sock, &cmd) {
                    Ok(feedback) => {
                        let msg = if feedback.is_empty() {
                            format!("{} set to {validated}", key.property_key())
                        } else {
                            feedback.join(" | ")
                        };
                        self.push_log("LIVE", msg, GREEN);
                        self.pending.remove(&key);
                    }
                    Err(e) => {
                        self.push_log("ERR", format!("Live apply failed: {e}"), RED);
                    }
                }
            } else {
                let entry = self
                    .pending
                    .entry(key)
                    .or_insert_with(|| (old_val.clone(), validated.clone()));
                entry.1.clone_from(&validated);
                if entry.0 == entry.1 {
                    self.pending.remove(&key);
                } else {
                    self.push_log(
                        "SAVED",
                        format!("{}={validated} (restart)", key.property_key()),
                        YELLOW,
                    );
                }
            }
        } else {
            self.push_log(
                "SAVED",
                format!("{}={validated} (next start)", key.property_key()),
                YELLOW,
            );
        }
    }

    fn copy_address(&mut self) {
        let (addr, _label) = self.join_addr();
        match copy_to_clipboard(&addr) {
            Ok(()) => {
                self.copied_until = Some(Instant::now() + Duration::from_secs(3));
                self.push_log("COPY", format!("{addr} (paste in MC)"), GREEN);
            }
            Err(e) => {
                self.push_log("ERR", e, RED);
            }
        }
    }

    fn submit_command(&mut self) {
        let cmd = self.input.trim().to_owned();
        if cmd.is_empty() {
            return;
        }
        self.input.clear();
        self.history_idx = None;
        if self.history.last() != Some(&cmd) {
            self.history.push(cmd.clone());
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
        }
        self.push_log(">", cmd.clone(), CYAN);

        if cmd == "quit" || cmd == "detach" {
            self.should_quit = true;
            return;
        }

        let Some(sock) = self.socket.as_deref() else {
            self.push_log(
                "ERR",
                "Server is not running (no control socket). Start it with `soulshale run`.",
                RED,
            );
            return;
        };
        match client::run_command(sock, &cmd) {
            Ok(feedback) => {
                for line in feedback {
                    self.push_log("LIVE", line, GREEN);
                }
                self.refresh_state();
            }
            Err(e) => self.push_log("ERR", e, RED),
        }
    }

    fn restart_server(&mut self) {
        if !self.state.running {
            self.push_log(
                "INFO",
                "Server is stopped. Start it with `soulshale run`.",
                CYAN,
            );
            return;
        }
        let Some(sock) = self.socket.as_deref() else {
            self.push_log("ERR", "No control socket configured for restart.", RED);
            return;
        };
        match client::run_command(sock, "stop") {
            Ok(_) => {
                self.pending.clear();
                self.push_log(
                    "INFO",
                    "Stop sent to apply pending changes. Restart with `soulshale run`.",
                    YELLOW,
                );
                self.refresh_state();
            }
            Err(e) => self.push_log("ERR", format!("Restart failed: {e}"), RED),
        }
    }

    fn history_step(&mut self, older: bool) {
        if self.history.is_empty() {
            return;
        }
        let next = match (self.history_idx, older) {
            (None, true) => Some(self.history.len() - 1),
            (None, false) => None,
            (Some(0), true) => Some(0),
            (Some(i), true) => Some(i - 1),
            (Some(i), false) if i + 1 < self.history.len() => Some(i + 1),
            (Some(_), false) => None,
        };
        self.history_idx = next;
        self.input = next
            .and_then(|i| self.history.get(i).cloned())
            .unwrap_or_default();
    }

    fn handle_key(&mut self, key: Key) {
        match key {
            Key::CtrlQ | Key::CtrlC => self.should_quit = true,
            Key::CtrlY => self.copy_address(),
            Key::CtrlR => self.restart_server(),
            Key::Tab => {
                self.focus = match self.focus {
                    Focus::Settings => Focus::Console,
                    Focus::Console => Focus::Settings,
                };
            }
            Key::Up => match self.focus {
                Focus::Settings => {
                    self.selected = self.selected.saturating_sub(1);
                }
                Focus::Console => self.history_step(true),
            },
            Key::Down => match self.focus {
                Focus::Settings => {
                    if self.selected + 1 < SettingKey::ALL.len() {
                        self.selected += 1;
                    }
                }
                Focus::Console => self.history_step(false),
            },
            Key::Left => {
                if self.focus == Focus::Settings {
                    self.adjust_selected(-1);
                }
            }
            Key::Right => {
                if self.focus == Focus::Settings {
                    self.adjust_selected(1);
                }
            }
            Key::Enter => match self.focus {
                Focus::Console => self.submit_command(),
                Focus::Settings => self.adjust_selected(1),
            },
            Key::Backspace => {
                if self.focus == Focus::Console {
                    self.input.pop();
                }
            }
            Key::Char(c) => {
                if self.focus == Focus::Settings {
                    self.focus = Focus::Console;
                }
                self.input.push(c);
            }
            Key::Unknown => {}
        }
    }

    fn render(&self, width: usize, height: usize) -> String {
        let total_w = width.max(78);
        let inner_w = total_w.saturating_sub(2);
        let left_w = (inner_w / 2).clamp(36, 52);
        let right_w = inner_w.saturating_sub(left_w + 1);
        let body_h = height.saturating_sub(8).max(12);

        let mut out = String::with_capacity(4096);
        out.push_str("\x1b[H\x1b[2J");

        // Header line
        let state_dot = if self.state.running {
            format!("{GREEN}● running{RESET}")
        } else {
            format!("{DIM}○ stopped{RESET}")
        };
        let ver = self
            .state
            .version
            .as_deref()
            .map_or_else(|| env!("CARGO_PKG_VERSION"), |v| v);
        let header_plain = format!(
            " {} · soulshale {} · {} running ",
            self.server_name,
            ver,
            if self.state.running { "●" } else { "○" }
        );
        let header_colored = format!(
            " {BOLD}{}{RESET} · {CYAN}soulshale {ver}{RESET} · {state_dot} ",
            self.server_name
        );
        let top_dash = inner_w.saturating_sub(display_len(&header_plain) + 1);
        out.push_str(&format!(
            "{DIM}┌─{RESET}{header_colored}{DIM}{}┐{RESET}\r\n",
            "─".repeat(top_dash)
        ));

        // Stats bar
        let max_p = self.state.max_players.map_or_else(
            || current_value(&self.props, SettingKey::MaxPlayers),
            |m| m.to_string(),
        );
        let tps = self
            .state
            .tps
            .map_or_else(|| "-".to_owned(), |v| format!("{v:.1}"));
        let mspt = self
            .state
            .mspt_ms
            .map_or_else(|| "-".to_owned(), |v| format!("{v:.1} ms"));
        let (addr, label) = self.join_addr();
        let copied = self.copied_until.is_some_and(|t| Instant::now() < t);
        let copied_tag = if copied {
            format!(" {GREEN}[copied]{RESET}")
        } else {
            String::new()
        };
        let copied_plain = if copied { " [copied]" } else { "" };
        let sock_display = self.socket.as_deref().map_or_else(
            || "none".to_owned(),
            |p| {
                p.strip_prefix(&self.dir).map_or_else(
                    |_| p.display().to_string(),
                    |r| format!("./{}", r.display()),
                )
            },
        );
        let stats_plain = format!(
            " Players: {} / {}   TPS: {tps}   MSPT: {mspt}   Join: {addr} ({label}){copied_plain}   Socket: {sock_display}",
            self.state.players, max_p
        );
        let stats_colored = format!(
            " Players: {BOLD}{} / {max_p}{RESET}   TPS: {tps}   MSPT: {mspt}   Join: {BOLD}{addr}{RESET} {DIM}({label}){RESET}{copied_tag}   Socket: {DIM}{sock_display}{RESET}",
            self.state.players
        );
        let pad = inner_w.saturating_sub(display_len(&stats_plain));
        out.push_str(&format!(
            "{DIM}│{RESET}{stats_colored}{}{DIM}│{RESET}\r\n",
            " ".repeat(pad)
        ));

        // Divider into two panes
        out.push_str(&format!(
            "{DIM}├{}┬{}┤{RESET}\r\n",
            "─".repeat(left_w),
            "─".repeat(right_w)
        ));

        // Pane headers
        let left_title_color = if self.focus == Focus::Settings {
            CYAN
        } else {
            ""
        };
        let right_title_color = if self.focus == Focus::Console {
            CYAN
        } else {
            ""
        };
        let left_hdr_plain = format!(" {:<24} {:<10}", "SETTINGS", "APPLIES");
        let left_hdr = format!(
            " {left_title_color}{BOLD}{:<24}{RESET} {left_title_color}{BOLD}{:<10}{RESET}",
            "SETTINGS", "APPLIES"
        );
        let right_hdr_plain = " LIVE CONSOLE";
        let right_hdr = format!(" {right_title_color}{BOLD}LIVE CONSOLE{RESET}");
        out.push_str(&format!(
            "{DIM}│{RESET}{left_hdr}{}{DIM}│{RESET}{right_hdr}{}{DIM}│{RESET}\r\n",
            " ".repeat(left_w.saturating_sub(display_len(&left_hdr_plain))),
            " ".repeat(right_w.saturating_sub(display_len(right_hdr_plain)))
        ));

        // Build left rows
        let mut left_rows: Vec<(String, String)> = Vec::new();
        for (i, &key) in SettingKey::ALL.iter().enumerate() {
            let val = current_value(&self.props, key);
            let pending_pair = self.pending.get(&key);
            let mode = classify_apply_mode(key, self.state.running, pending_pair.is_some());
            let val_disp = match pending_pair {
                Some((old, _)) => format!("{val} (was {old})"),
                None => val,
            };
            let is_sel = self.focus == Focus::Settings && i == self.selected;
            let row_plain = truncate(
                &format!(" {:<26} {:<13} {}", key.label(), val_disp, mode.tag()),
                left_w,
            );
            let mode_color = match mode {
                ApplyMode::Live => GREEN,
                ApplyMode::Restart => YELLOW,
                ApplyMode::NextStart => DIM,
            };
            let row_colored = if is_sel {
                let padded = format!("{row_plain:<width$}", width = left_w);
                format!("{SEL_BG}{padded}{RESET}")
            } else {
                let val_short = truncate(&val_disp, 13);
                let base = format!(" {:<26} {:<13} ", key.label(), val_short);
                let rem = left_w.saturating_sub(display_len(&base) + display_len(mode.tag()));
                format!("{base}{mode_color}{}{RESET}{}", mode.tag(), " ".repeat(rem))
            };
            left_rows.push((row_plain, row_colored));
        }

        if !self.pending.is_empty() {
            left_rows.push((String::new(), String::new()));
            let count = self.pending.len();
            let summary = self
                .pending
                .iter()
                .map(|(k, (old, new))| format!("{}: {old} -> {new}", k.property_key()))
                .collect::<Vec<_>>()
                .join(", ");
            let notice = truncate(
                &format!(" ! {count} change(s) waiting for restart ({summary})"),
                left_w,
            );
            left_rows.push((notice.clone(), format!("{YELLOW}{notice}{RESET}")));
            let hint = truncate(" Press [Ctrl+R] to restart and apply", left_w);
            left_rows.push((hint.clone(), format!("{DIM}{hint}{RESET}")));
        } else if let Some((note, color)) = &self.status_note {
            left_rows.push((String::new(), String::new()));
            let line = truncate(&format!(" {note}"), left_w);
            left_rows.push((line.clone(), format!("{color}{line}{RESET}")));
        }

        // Build right rows (latest log entries)
        let log_start = self.logs.len().saturating_sub(body_h);
        let right_entries: Vec<&LogEntry> = self.logs.iter().skip(log_start).collect();

        for row in 0..body_h {
            let (lp, lc) = left_rows
                .get(row)
                .map_or((String::new(), String::new()), |(p, c)| {
                    (p.clone(), c.clone())
                });
            let lpad = left_w.saturating_sub(display_len(&lp));

            let (rp, rc) = if let Some(entry) = right_entries.get(row) {
                let prefix = format!(" [{}] {:<5} ", entry.time, entry.tag);
                let avail = right_w.saturating_sub(display_len(&prefix));
                let msg = truncate(&entry.text, avail);
                let plain = format!("{prefix}{msg}");
                let colored = format!(
                    " {DIM}[{}]{RESET} {}{:<5}{RESET} {msg}",
                    entry.time, entry.color, entry.tag
                );
                (plain, colored)
            } else {
                (String::new(), String::new())
            };
            let rpad = right_w.saturating_sub(display_len(&rp));

            out.push_str(&format!(
                "{DIM}│{RESET}{lc}{}{DIM}│{RESET}{rc}{}{DIM}│{RESET}\r\n",
                " ".repeat(lpad),
                " ".repeat(rpad)
            ));
        }

        // Prompt separator
        out.push_str(&format!(
            "{DIM}├{}┴{}┤{RESET}\r\n",
            "─".repeat(left_w),
            "─".repeat(right_w)
        ));

        // Bottom input bar
        let cursor = if self.focus == Focus::Console {
            "█"
        } else {
            " "
        };
        let prompt_plain = truncate(&format!(" > {}{cursor}", self.input), inner_w);
        let prompt_color = if self.focus == Focus::Console {
            CYAN
        } else {
            DIM
        };
        let ppad = inner_w.saturating_sub(display_len(&prompt_plain));
        out.push_str(&format!(
            "{DIM}│{RESET} {prompt_color}{BOLD}>{RESET} {}{}{}{DIM}│{RESET}\r\n",
            truncate(&self.input, inner_w.saturating_sub(4)),
            cursor,
            " ".repeat(ppad)
        ));

        // Bottom border
        out.push_str(&format!("{DIM}└{}┘{RESET}\r\n", "─".repeat(inner_w)));

        // Keybind footer
        out.push_str(&format!(
            " {DIM}[Enter] send  [Tab] switch pane  [↑/↓] navigate/history  [←/→] change value  [Ctrl+Y] copy addr  [Ctrl+R] restart  [Ctrl+Q] detach{RESET}\r\n"
        ));

        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Enter,
    Tab,
    Up,
    Down,
    Left,
    Right,
    Backspace,
    CtrlQ,
    CtrlC,
    CtrlY,
    CtrlR,
    Char(char),
    Unknown,
}

/// Runs the interactive TUI (or falls back to a line prompt when non-interactive).
pub fn run(dir: &Path) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return run_line_fallback(dir);
    }
    #[cfg(unix)]
    {
        run_unix_tui(dir)
    }
    #[cfg(not(unix))]
    {
        run_line_fallback(dir)
    }
}

/// Simple line-prompt fallback for pipes, non-TTY environments, or Windows without raw mode.
fn run_line_fallback(dir: &Path) -> Result<(), String> {
    let mut app = App::new(dir);
    let (addr, label) = app.join_addr();
    println!(
        "{} · soulshale {} · {}",
        app.server_name,
        env!("CARGO_PKG_VERSION"),
        if app.state.running {
            "running"
        } else {
            "stopped"
        }
    );
    println!("Join: {addr} ({label})");
    println!("Type a server command, `copy` to copy address, or `quit` to detach.");

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    loop {
        print!("> ");
        let _ = stdout.flush();
        let mut line = String::new();
        let read = stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| format!("Read error: {e}"))?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed == "quit" || trimmed == "exit" || trimmed == "detach" {
            break;
        }
        if trimmed == "copy" {
            app.copy_address();
            if let Some(last) = app.logs.back() {
                println!("{}  {}", last.tag, last.text);
            }
            continue;
        }
        app.input = trimmed.to_owned();
        app.submit_command();
        if let Some(last) = app.logs.back() {
            println!("{}  {}", last.tag, last.text);
        }
    }
    Ok(())
}

#[cfg(unix)]
struct RawModeGuard {
    original: nix::sys::termios::Termios,
}

#[cfg(unix)]
impl RawModeGuard {
    fn enter() -> Result<Self, String> {
        let original = nix::sys::termios::tcgetattr(io::stdin())
            .map_err(|e| format!("Cannot read terminal attributes: {e}"))?;
        let mut raw = original.clone();
        nix::sys::termios::cfmakeraw(&mut raw);
        nix::sys::termios::tcsetattr(io::stdin(), nix::sys::termios::SetArg::TCSANOW, &raw)
            .map_err(|e| format!("Cannot enable raw mode: {e}"))?;
        let mut out = io::stdout();
        let _ = out.write_all(b"\x1b[?1049h\x1b[?25l");
        let _ = out.flush();
        Ok(Self { original })
    }
}

#[cfg(unix)]
impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = nix::sys::termios::tcsetattr(
            io::stdin(),
            nix::sys::termios::SetArg::TCSANOW,
            &self.original,
        );
        let mut out = io::stdout();
        let _ = out.write_all(b"\x1b[?25h\x1b[?1049l");
        let _ = out.flush();
    }
}

#[cfg(unix)]
fn terminal_size() -> (usize, usize) {
    // SAFETY: `TIOCGWINSZ` writes into our stack-allocated `winsize` struct.
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0
            && ws.ws_col > 0
            && ws.ws_row > 0
        {
            return (usize::from(ws.ws_col), usize::from(ws.ws_row));
        }
    }
    (112, 32)
}

#[cfg(unix)]
fn run_unix_tui(dir: &Path) -> Result<(), String> {
    use std::io::Read as _;
    use std::os::fd::AsFd as _;

    let _guard = RawModeGuard::enter()?;
    let mut app = App::new(dir);

    // Optional background event reader for live logs from the control socket.
    let (log_tx, log_rx) = mpsc::channel::<String>();
    if let Some(sock_path) = app.socket.clone()
        && let Ok(stream) = client::connect(&sock_path)
    {
        std::thread::spawn(move || {
            let reader = io::BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&line)
                    && val.get("event").and_then(serde_json::Value::as_str) == Some("log")
                    && let Some(msg) = val.get("line").and_then(serde_json::Value::as_str)
                    && log_tx.send(msg.to_owned()).is_err()
                {
                    break;
                }
            }
        });
    }

    let mut stdout = io::stdout();
    let mut stdin = io::stdin();
    let mut buf = [0u8; 32];

    while !app.should_quit {
        while let Ok(line) = log_rx.try_recv() {
            app.logs.push_back(parse_log_line(&line));
            if app.logs.len() > MAX_LOG_LINES {
                app.logs.pop_front();
            }
        }
        if app.last_poll.elapsed() >= Duration::from_secs(2) {
            app.refresh_state();
        }
        let (w, h) = terminal_size();
        let frame = app.render(w, h);
        let _ = stdout.write_all(frame.as_bytes());
        let _ = stdout.flush();

        let fd = stdin.as_fd();
        let mut pfd = [nix::poll::PollFd::new(fd, nix::poll::PollFlags::POLLIN)];
        let timeout = nix::poll::PollTimeout::from(150u16);
        if matches!(nix::poll::poll(&mut pfd, timeout), Ok(n) if n > 0)
            && let Ok(n) = stdin.read(&mut buf)
            && n > 0
        {
            let key = parse_key(&buf[..n]);
            app.handle_key(key);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn parse_key(bytes: &[u8]) -> Key {
    match bytes {
        [0x11] => Key::CtrlQ,
        [0x03] => Key::CtrlC,
        [0x19] => Key::CtrlY,
        [0x12] => Key::CtrlR,
        [b'\r'] | [b'\n'] => Key::Enter,
        [b'\t'] => Key::Tab,
        [0x7f] | [0x08] => Key::Backspace,
        [0x1b, b'[', b'A'] => Key::Up,
        [0x1b, b'[', b'B'] => Key::Down,
        [0x1b, b'[', b'C'] => Key::Right,
        [0x1b, b'[', b'D'] => Key::Left,
        _ => std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.chars().next())
            .filter(|c| !c.is_control())
            .map_or(Key::Unknown, Key::Char),
    }
}

fn parse_port(props: &BTreeMap<String, String>) -> u16 {
    props
        .get("server-port")
        .and_then(|s| s.trim().parse::<u16>().ok())
        .unwrap_or(super::address::DEFAULT_PORT)
}

fn parse_log_line(line: &str) -> LogEntry {
    // Typical format: "[16:30:11] [Server thread/INFO]: message"
    let (time, rest) = if line.starts_with('[')
        && let Some(end) = line.find(']')
    {
        (
            line[1..end].to_owned(),
            line[end + 1..].trim_start().to_owned(),
        )
    } else {
        (now_hms(), line.to_owned())
    };
    let (tag, text, color) = if rest.contains("/ERROR") || rest.contains("ERR") {
        ("ERR", strip_thread_prefix(&rest), RED)
    } else if rest.contains("/WARN") {
        ("WARN", strip_thread_prefix(&rest), YELLOW)
    } else if rest.contains("Done (") || rest.contains("READY") {
        ("READY", strip_thread_prefix(&rest), GREEN)
    } else {
        ("INFO", strip_thread_prefix(&rest), CYAN)
    };
    LogEntry {
        time,
        tag: tag.to_owned(),
        text,
        color,
    }
}

fn strip_thread_prefix(s: &str) -> String {
    if let Some((_, after)) = s.split_once("]: ") {
        after.to_owned()
    } else {
        s.to_owned()
    }
}

fn now_hms() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    format!("{h:02}:{m:02}:{s:02}")
}

fn display_len(s: &str) -> usize {
    s.chars().count()
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i >= max_chars {
            break;
        }
        out.push(c);
    }
    out
}

#[allow(
    dead_code,
    reason = "used by CLI tests and future settings UI extensions"
)]
fn _ensure_settings_used() {
    let _ = settings::SettingKey::ALL;
}
