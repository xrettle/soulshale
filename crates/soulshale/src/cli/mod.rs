//! Built-in terminal CLI subcommands and interactive TUI console for Soulshale.
//!
//! Commands:
//! - `status [--dir <path>] [--json]`
//! - `address [--dir <path>] [--copy] [--json]`
//! - `set <key=value>... [--dir <path>] [--json]`
//! - `cmd <command...> [--dir <path>] [--json]`
//! - `logs [-n 50] [--follow] [--dir <path>]`
//! - `console` / `ui` `[--dir <path>]`

pub mod address;
pub mod client;
pub mod epk;
pub mod settings;
pub mod tui;

use std::collections::BTreeMap;
use std::io::BufRead as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{Value, json};

use address::{DEFAULT_PORT, address_label, copy_to_clipboard, detect_lan_ip, format_join_addr};
use settings::{
    SettingKey, classify_apply_mode, current_value, read_properties_map, update_properties_atomic,
    validate_setting,
};

/// `soulshale status [--dir <path>] [--json]`
pub fn status(args: impl Iterator<Item = String>) -> ExitCode {
    let Some((dir, as_json)) = parse_dir_json(args) else {
        return ExitCode::FAILURE;
    };
    let socket = client::resolve_socket_path(&dir);
    let state = client::fetch_state(socket.as_deref());
    let props = read_properties_map(&dir);
    let ip = detect_lan_ip();
    let port = props
        .get("server-port")
        .and_then(|s| s.trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    let join_addr = format_join_addr(ip, port);
    let label = address_label(ip);
    let server_name = props
        .get("motd")
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| "Soulshale Server".to_owned());

    if as_json {
        let settings_json: Vec<Value> = SettingKey::ALL
            .iter()
            .map(|&key| {
                let mode = classify_apply_mode(key, state.running, false);
                json!({
                    "label": key.label(),
                    "key": key.property_key(),
                    "value": current_value(&props, key),
                    "applies": mode.as_str(),
                })
            })
            .collect();
        let out = json!({
            "name": server_name,
            "running": state.running,
            "state": state.state,
            "players": state.players,
            "max_players": state.max_players.unwrap_or_else(|| current_value(&props, SettingKey::MaxPlayers).parse().unwrap_or(20)),
            "tps": state.tps,
            "mspt_ms": state.mspt_ms,
            "version": state.version,
            "mc_version": state.mc_version,
            "join_address": join_addr,
            "address_scope": label,
            "socket": socket.as_ref().map(|p| p.display().to_string()),
            "settings": settings_json,
        });
        println!("{out}");
        return ExitCode::SUCCESS;
    }

    let dot = if state.running {
        "● running"
    } else {
        "○ stopped"
    };
    let max_p = state.max_players.map_or_else(
        || current_value(&props, SettingKey::MaxPlayers),
        |m| m.to_string(),
    );
    let tps = state
        .tps
        .map_or_else(|| "-".to_owned(), |v| format!("{v:.1}"));
    let mspt = state
        .mspt_ms
        .map_or_else(|| "-".to_owned(), |v| format!("{v:.1} ms"));
    println!(
        "{server_name} · soulshale {} · {dot}",
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "Players: {} / {max_p}   TPS: {tps}   MSPT: {mspt}   Join: {join_addr} ({label})",
        state.players
    );
    if let Some(sock) = &socket {
        println!("Socket: {}", sock.display());
    }
    println!();
    println!("{:<28} {:<20} APPLIES", "SETTING", "VALUE");
    println!("{}", "-".repeat(62));
    for &key in SettingKey::ALL {
        let mode = classify_apply_mode(key, state.running, false);
        println!(
            "{:<28} {:<20} {}",
            key.label(),
            current_value(&props, key),
            mode.tag()
        );
    }
    ExitCode::SUCCESS
}

/// `soulshale address [--dir <path>] [--copy] [--json]`
pub fn address_cmd(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut do_copy = false;
    let mut as_json = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => {
                let Some(path) = args.next() else {
                    eprintln!("--dir needs a path");
                    return ExitCode::FAILURE;
                };
                dir = PathBuf::from(path);
            }
            "--copy" => do_copy = true,
            "--json" => as_json = true,
            other => {
                eprintln!("Unknown option {other:?}");
                return ExitCode::FAILURE;
            }
        }
    }
    let props = read_properties_map(&dir);
    let ip = detect_lan_ip();
    let port = props
        .get("server-port")
        .and_then(|s| s.trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    let addr = format_join_addr(ip, port);
    let label = address_label(ip);

    let mut copied = false;
    if do_copy {
        match copy_to_clipboard(&addr) {
            Ok(()) => copied = true,
            Err(e) => {
                eprintln!("{e}");
                if !as_json {
                    println!("{addr}");
                }
                return ExitCode::FAILURE;
            }
        }
    }

    if as_json {
        println!(
            "{}",
            json!({
                "address": addr,
                "ip": ip.to_string(),
                "port": port,
                "scope": label,
                "copied": copied,
            })
        );
    } else if copied {
        println!("{addr} ({label}) [copied]");
    } else {
        println!("{addr} ({label})");
        println!("Note: Internet play requires Tailscale, port forwarding, or Soulshale's tunnel.");
    }
    ExitCode::SUCCESS
}

/// `soulshale set <key=value>... [--dir <path>] [--json]`
pub fn set_cmd(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut as_json = false;
    let mut pairs: Vec<(SettingKey, String)> = Vec::new();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => {
                let Some(path) = args.next() else {
                    eprintln!("--dir needs a path");
                    return ExitCode::FAILURE;
                };
                dir = PathBuf::from(path);
            }
            "--json" => as_json = true,
            other => {
                let Some((raw_key, raw_val)) = other.split_once('=') else {
                    eprintln!("Expected key=value, got {other:?}");
                    return ExitCode::FAILURE;
                };
                let Some(key) = SettingKey::parse(raw_key) else {
                    eprintln!("Unknown setting key {raw_key:?}");
                    return ExitCode::FAILURE;
                };
                match validate_setting(key, raw_val) {
                    Ok(valid) => pairs.push((key, valid)),
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
        }
    }

    if pairs.is_empty() {
        eprintln!("Usage: soulshale set <key=value>... [--dir <path>] [--json]");
        return ExitCode::FAILURE;
    }

    let path = dir.join(soulshale_config::PROPERTIES_FILE);
    let mut updates = BTreeMap::new();
    for (key, val) in &pairs {
        updates.insert(key.property_key().to_owned(), val.clone());
    }
    if let Err(e) = update_properties_atomic(&path, &updates) {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }

    let socket = client::resolve_socket_path(&dir);
    let state = client::fetch_state(socket.as_deref());
    let mut results = Vec::new();

    for (key, val) in pairs {
        let mut applied_live = false;
        let mut error = None;
        if state.running
            && let Some(cmd) = key.live_command(&val)
            && let Some(sock) = socket.as_deref()
        {
            match client::run_command(sock, &cmd) {
                Ok(_) => applied_live = true,
                Err(e) => error = Some(e),
            }
        }
        let mode = classify_apply_mode(
            key,
            state.running,
            !applied_live && !key.supports_live_apply(),
        );
        results.push(json!({
            "key": key.property_key(),
            "value": val,
            "applies": mode.as_str(),
            "applied_live": applied_live,
            "error": error,
        }));
        if !as_json {
            if applied_live {
                println!("LIVE   {}={val}", key.property_key());
            } else {
                println!("SAVED  {}={val} {}", key.property_key(), mode.tag());
            }
        }
    }

    if as_json {
        println!("{}", json!({"ok": true, "updated": results}));
    }
    ExitCode::SUCCESS
}

/// `soulshale cmd <command...> [--dir <path>] [--json]`
pub fn cmd_cmd(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut as_json = false;
    let mut parts = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => {
                let Some(path) = args.next() else {
                    eprintln!("--dir needs a path");
                    return ExitCode::FAILURE;
                };
                dir = PathBuf::from(path);
            }
            "--json" => as_json = true,
            _ => parts.push(arg),
        }
    }
    if parts.is_empty() {
        eprintln!("Usage: soulshale cmd <command...> [--dir <path>] [--json]");
        return ExitCode::FAILURE;
    }
    let command = parts.join(" ");
    let Some(sock) = client::resolve_socket_path(&dir) else {
        eprintln!("No control socket found for {}", dir.display());
        return ExitCode::FAILURE;
    };
    match client::run_command(&sock, &command) {
        Ok(feedback) => {
            if as_json {
                println!(
                    "{}",
                    json!({"ok": true, "command": command, "feedback": feedback})
                );
            } else {
                for line in feedback {
                    println!("{line}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if as_json {
                println!("{}", json!({"ok": false, "error": e}));
            } else {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}

/// `soulshale logs [-n 50] [--follow] [--dir <path>]`
pub fn logs_cmd(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut lines = 50usize;
    let mut follow = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => {
                let Some(path) = args.next() else {
                    eprintln!("--dir needs a path");
                    return ExitCode::FAILURE;
                };
                dir = PathBuf::from(path);
            }
            "-n" | "--lines" => {
                let Some(raw) = args.next() else {
                    eprintln!("{arg} needs a number");
                    return ExitCode::FAILURE;
                };
                match raw.parse::<usize>() {
                    Ok(n) => lines = n,
                    Err(_) => {
                        eprintln!("Invalid line count {raw:?}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            "-f" | "--follow" => follow = true,
            other => {
                eprintln!("Unknown option {other:?}");
                return ExitCode::FAILURE;
            }
        }
    }

    let socket = client::resolve_socket_path(&dir);
    let initial = socket
        .as_deref()
        .and_then(|s| client::log_tail(s, lines).ok())
        .unwrap_or_else(|| client::file_log_tail(&dir, lines));

    for line in initial {
        println!("{line}");
    }

    if !follow {
        return ExitCode::SUCCESS;
    }

    #[cfg(unix)]
    if let Some(sock) = socket
        && let Ok(stream) = client::connect(&sock)
    {
        let reader = std::io::BufReader::new(stream);
        for incoming in reader.lines().map_while(Result::ok) {
            if let Ok(val) = serde_json::from_str::<Value>(&incoming)
                && val.get("event").and_then(Value::as_str) == Some("log")
                && let Some(msg) = val.get("line").and_then(Value::as_str)
            {
                println!("{msg}");
            }
        }
        return ExitCode::SUCCESS;
    }

    follow_log_file(&dir.join("logs").join("latest.log"));
    ExitCode::SUCCESS
}

/// `soulshale import-epk <file.epk> [--dir <path>] [--world <name>]`
pub fn import_epk_cmd(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    let mut epk_path = None;
    let mut world_override = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => {
                let Some(path) = args.next() else {
                    eprintln!("--dir needs a path");
                    return ExitCode::FAILURE;
                };
                dir = PathBuf::from(path);
            }
            "--world" => {
                let Some(name) = args.next() else {
                    eprintln!("--world needs a folder name");
                    return ExitCode::FAILURE;
                };
                world_override = Some(name);
            }
            other if epk_path.is_none() && !other.starts_with("--") => {
                epk_path = Some(PathBuf::from(other));
            }
            other => {
                eprintln!("Unknown option {other:?}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(epk_path) = epk_path else {
        eprintln!("Usage: soulshale import-epk <file.epk> [--dir <path>] [--world <name>]");
        return ExitCode::FAILURE;
    };
    let props = read_properties_map(&dir);
    let world_name = world_override
        .or_else(|| {
            props
                .get("level-name")
                .filter(|s| !s.trim().is_empty())
                .cloned()
        })
        .unwrap_or_else(|| "world".to_owned());
    let target = dir.join(&world_name);
    match epk::extract_epk(&epk_path, &target) {
        Ok(summary) => {
            println!(
                "Extracted {} ({} files, {} bytes) into {}",
                summary.archive_name,
                summary.files_written,
                summary.bytes_written,
                target.display()
            );
            if !summary.file_type.is_empty() {
                println!("EPK type: {}", summary.file_type);
            }
            if !summary.has_level_dat {
                eprintln!("Warning: no level.dat found inside archive.");
            }
            if let Some(warn) = summary.legacy_warning {
                eprintln!("Warning: {warn}");
            }
            println!(
                "Start the server with: soulshale run --dir {}",
                dir.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Failed to import .epk: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `soulshale console` / `soulshale ui` `[--dir <path>]`
pub fn console_cmd(mut args: impl Iterator<Item = String>) -> ExitCode {
    let mut dir = PathBuf::from(".");
    while let Some(arg) = args.next() {
        if arg == "--dir" {
            let Some(path) = args.next() else {
                eprintln!("--dir needs a path");
                return ExitCode::FAILURE;
            };
            dir = PathBuf::from(path);
        } else {
            eprintln!("Unknown option {arg:?}");
            return ExitCode::FAILURE;
        }
    }
    match tui::run(&dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_dir_json(mut args: impl Iterator<Item = String>) -> Option<(PathBuf, bool)> {
    let mut dir = PathBuf::from(".");
    let mut as_json = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => {
                let path = args.next()?;
                dir = PathBuf::from(path);
            }
            "--json" => as_json = true,
            other => {
                eprintln!("Unknown option {other:?}");
                return None;
            }
        }
    }
    Some((dir, as_json))
}

fn follow_log_file(path: &Path) {
    let mut offset = std::fs::metadata(path).map_or(0, |m| m.len());
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if meta.len() < offset {
            offset = 0;
        }
        if meta.len() == offset {
            continue;
        }
        let Ok(mut file) = std::fs::File::open(path) else {
            continue;
        };
        use std::io::Seek as _;
        if file.seek(std::io::SeekFrom::Start(offset)).is_err() {
            continue;
        }
        let reader = std::io::BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            println!("{line}");
        }
        offset = meta.len();
    }
}
