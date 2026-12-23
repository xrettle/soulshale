//! Thin client for Soulshale's Unix control socket (`[admin] control-socket`).

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Resolves the control socket path from `soulshale.toml` (or env override),
/// falling back to `<dir>/control.sock` when a socket file exists there.
pub fn resolve_socket_path(dir: &Path) -> Option<PathBuf> {
    if let Ok(config) = soulshale_config::Config::peek(dir) {
        let configured = config.server.admin.control_socket.trim();
        if !configured.is_empty() {
            let path = PathBuf::from(configured);
            return Some(if path.is_absolute() {
                path
            } else {
                dir.join(path)
            });
        }
    }
    let fallback = dir.join("control.sock");
    fallback.exists().then_some(fallback)
}

/// Snapshot of the server's runtime state returned by `{"op":"state"}`.
#[derive(Clone, Debug, Default)]
pub struct ServerState {
    pub running: bool,
    pub state: String,
    pub players: u64,
    pub max_players: Option<u64>,
    pub tps: Option<f64>,
    pub mspt_ms: Option<f64>,
    pub version: Option<String>,
    pub mc_version: Option<String>,
}

impl ServerState {
    pub fn from_json(value: &Value) -> Self {
        let state = value
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_owned();
        let running = matches!(state.as_str(), "awake" | "starting");
        Self {
            running,
            state,
            players: value.get("players").and_then(Value::as_u64).unwrap_or(0),
            max_players: value.get("max_players").and_then(Value::as_u64),
            tps: value.get("tps").and_then(Value::as_f64),
            mspt_ms: value.get("mspt_ms").and_then(Value::as_f64),
            version: value
                .get("version")
                .and_then(Value::as_str)
                .map(str::to_owned),
            mc_version: value
                .get("mc_version")
                .and_then(Value::as_str)
                .map(str::to_owned),
        }
    }

    pub fn stopped() -> Self {
        Self {
            running: false,
            state: "stopped".to_owned(),
            ..Self::default()
        }
    }
}

#[cfg(unix)]
mod unix_client {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::time::Duration;

    use serde_json::{Value, json};

    /// Sends a single JSON request over the control socket and returns its matching response,
    /// skipping any asynchronous `{"event":...}` lines that arrive first.
    pub fn request(path: &Path, payload: &Value, timeout: Duration) -> Result<Value, String> {
        let mut stream = UnixStream::connect(path)
            .map_err(|e| format!("Cannot connect to {}: {e}", path.display()))?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        let mut line = payload.to_string();
        line.push('\n');
        stream
            .write_all(line.as_bytes())
            .map_err(|e| format!("Write failed: {e}"))?;

        let reader = BufReader::new(stream);
        for incoming in reader.lines() {
            let text = incoming.map_err(|e| format!("Read failed: {e}"))?;
            if text.trim().is_empty() {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            if value.get("event").is_some() {
                continue;
            }
            return Ok(value);
        }
        Err("Control socket closed before answering".to_owned())
    }

    /// Connects a streaming client suitable for the interactive TUI or `logs --follow`.
    pub fn connect(path: &Path) -> Result<UnixStream, String> {
        UnixStream::connect(path).map_err(|e| format!("Cannot connect to {}: {e}", path.display()))
    }

    pub fn run_command(path: &Path, line: &str) -> Result<Vec<String>, String> {
        let cleaned = line.trim().strip_prefix('/').unwrap_or(line.trim());
        let answer = request(
            path,
            &json!({"op": "run", "line": cleaned, "source": "console"}),
            Duration::from_secs(15),
        )?;
        if answer.get("ok").and_then(Value::as_bool) != Some(true) {
            let err = answer
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("command failed");
            return Err(err.to_owned());
        }
        let feedback = answer
            .get("feedback")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(feedback)
    }

    pub fn log_tail(path: &Path, lines: usize) -> Result<Vec<String>, String> {
        let answer = request(
            path,
            &json!({"op": "log_tail", "lines": lines}),
            Duration::from_secs(5),
        )?;
        if answer.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err("Failed to fetch log tail".to_owned());
        }
        Ok(answer
            .get("lines")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(unix)]
pub use unix_client::{connect, log_tail, request, run_command};

/// Fetches the current server state via the control socket if reachable.
#[cfg(unix)]
pub fn fetch_state(socket: Option<&Path>) -> ServerState {
    let Some(path) = socket else {
        return ServerState::stopped();
    };
    let req = serde_json::json!({"op": "state"});
    match request(path, &req, std::time::Duration::from_secs(2)) {
        Ok(val) if val.get("ok").and_then(Value::as_bool) == Some(true) => {
            ServerState::from_json(&val)
        }
        _ => ServerState::stopped(),
    }
}

#[cfg(not(unix))]
pub fn fetch_state(_socket: Option<&Path>) -> ServerState {
    ServerState::stopped()
}

#[cfg(not(unix))]
pub fn run_command(_path: &Path, _line: &str) -> Result<Vec<String>, String> {
    Err("Control socket commands are only supported on Unix".to_owned())
}

#[cfg(not(unix))]
pub fn log_tail(_path: &Path, _lines: usize) -> Result<Vec<String>, String> {
    Err("Control socket log tailing is only supported on Unix".to_owned())
}

/// Reads the last `count` lines from `<dir>/logs/latest.log`.
pub fn file_log_tail(dir: &Path, count: usize) -> Vec<String> {
    let path = dir.join("logs").join("latest.log");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].iter().map(|l| (*l).to_owned()).collect()
}
