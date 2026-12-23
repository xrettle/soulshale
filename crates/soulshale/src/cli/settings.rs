//! Core server settings: strict validation, live vs restart classification,
//! and atomic comment-preserving updates to `server.properties`.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;

use soulshale_config::{PROPERTIES_FILE, properties};

/// The curated settings shown in the TUI and editable via `soulshale set`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettingKey {
    Difficulty,
    GameMode,
    MaxPlayers,
    OnlineMode,
    AllowCheats,
    WhiteList,
    Motd,
    ViewDistance,
    SimulationDistance,
    Port,
}

impl SettingKey {
    /// Display order in the TUI `SETTINGS` pane and `status` output.
    pub const ALL: &'static [SettingKey] = &[
        SettingKey::Difficulty,
        SettingKey::GameMode,
        SettingKey::MaxPlayers,
        SettingKey::OnlineMode,
        SettingKey::AllowCheats,
        SettingKey::WhiteList,
        SettingKey::Motd,
        SettingKey::ViewDistance,
        SettingKey::SimulationDistance,
        SettingKey::Port,
    ];

    /// Parses a CLI key name (accepting both `server.properties` keys and UI labels).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "difficulty" | "world.difficulty" => Some(Self::Difficulty),
            "gamemode" | "game-mode" | "game_mode" | "world.game_mode" => Some(Self::GameMode),
            "max-players" | "max_players" | "server.max_players" => Some(Self::MaxPlayers),
            "online-mode" | "online_mode" | "server.online_mode" => Some(Self::OnlineMode),
            "allow-cheats" | "allow_cheats" | "server.allow_cheats" => Some(Self::AllowCheats),
            "white-list" | "white_list" | "whitelist" | "server.white_list" => {
                Some(Self::WhiteList)
            }
            "motd" | "server.motd" => Some(Self::Motd),
            "view-distance" | "view_distance" | "server.view_distance" => Some(Self::ViewDistance),
            "simulation-distance" | "simulation_distance" | "server.simulation_distance" => {
                Some(Self::SimulationDistance)
            }
            "port" | "server-port" | "server_port" | "server.port" => Some(Self::Port),
            _ => None,
        }
    }

    /// The dotted display label shown in the TUI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Difficulty => "world.difficulty",
            Self::GameMode => "world.game_mode",
            Self::MaxPlayers => "server.max_players",
            Self::OnlineMode => "server.online_mode",
            Self::AllowCheats => "server.allow_cheats",
            Self::WhiteList => "server.white_list",
            Self::Motd => "server.motd",
            Self::ViewDistance => "server.view_distance",
            Self::SimulationDistance => "server.simulation_distance",
            Self::Port => "server.port",
        }
    }

    /// The underlying `server.properties` key.
    pub fn property_key(self) -> &'static str {
        match self {
            Self::Difficulty => "difficulty",
            Self::GameMode => "gamemode",
            Self::MaxPlayers => "max-players",
            Self::OnlineMode => "online-mode",
            Self::AllowCheats => "allow-cheats",
            Self::WhiteList => "white-list",
            Self::Motd => "motd",
            Self::ViewDistance => "view-distance",
            Self::SimulationDistance => "simulation-distance",
            Self::Port => "server-port",
        }
    }

    /// The Soulshale Inclusive default value as stored in `server.properties`.
    pub fn default_value(self) -> &'static str {
        match self {
            Self::Difficulty => "easy",
            Self::GameMode => "survival",
            Self::MaxPlayers => "20",
            Self::OnlineMode => "false",
            Self::AllowCheats => "true",
            Self::WhiteList => "false",
            Self::Motd => "Minecraft Server",
            Self::ViewDistance => "10",
            Self::SimulationDistance => "10",
            Self::Port => "25565",
        }
    }

    /// Whether changing this setting can be applied immediately via a server command.
    pub fn supports_live_apply(self) -> bool {
        matches!(self, Self::Difficulty | Self::GameMode)
    }

    /// The live console command for applying `value` to a running server, if supported.
    pub fn live_command(self, value: &str) -> Option<String> {
        match self {
            Self::Difficulty => Some(format!("difficulty {value}")),
            Self::GameMode => Some(format!("defaultgamemode {value}")),
            _ => None,
        }
    }

    /// Cycles the value forward (`delta = 1`) or backward (`delta = -1`) for `←`/`→` in the TUI.
    /// Returns `None` for free-text settings like `motd`.
    pub fn cycle(self, current: &str, delta: i32) -> Option<String> {
        match self {
            Self::Difficulty => cycle_list(DIFFICULTIES, current, delta),
            Self::GameMode => cycle_list(GAMEMODES, current, delta),
            Self::OnlineMode | Self::AllowCheats | Self::WhiteList => {
                let b = current.trim().eq_ignore_ascii_case("true");
                Some((!b).to_string())
            }
            Self::MaxPlayers => cycle_int(current, 1, 100, delta),
            Self::ViewDistance | Self::SimulationDistance => cycle_int(current, 2, 32, delta),
            Self::Port => cycle_int(current, 1024, 65535, delta),
            Self::Motd => None,
        }
    }
}

/// Allowed difficulties in order.
const DIFFICULTIES: &[&str] = &["peaceful", "easy", "normal", "hard"];
/// Allowed game modes in order.
const GAMEMODES: &[&str] = &["survival", "creative", "adventure", "spectator"];

fn cycle_list(values: &[&str], current: &str, delta: i32) -> Option<String> {
    let idx = values
        .iter()
        .position(|v| v.eq_ignore_ascii_case(current.trim()))
        .unwrap_or(0);
    let len = i32::try_from(values.len()).ok()?;
    let idx_i32 = i32::try_from(idx).ok()?;
    let next = (idx_i32 + delta).rem_euclid(len);
    let next_usize = usize::try_from(next).ok()?;
    values.get(next_usize).map(|s| (*s).to_owned())
}

fn cycle_int(current: &str, min: i32, max: i32, delta: i32) -> Option<String> {
    let val = current.trim().parse::<i32>().unwrap_or(min);
    let next = val.saturating_add(delta).clamp(min, max);
    Some(next.to_string())
}

/// When a setting change takes effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyMode {
    /// Applied immediately to the running server.
    Live,
    /// Saved to disk while running; takes effect after restart.
    Restart,
    /// Server is stopped (or key is not modified pending restart); applies on next start.
    NextStart,
}

impl ApplyMode {
    /// Short bracketed tag for table output.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Live => "[live]",
            Self::Restart => "[restart]",
            Self::NextStart => "[next start]",
        }
    }

    /// Plain JSON string name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Restart => "restart",
            Self::NextStart => "next_start",
        }
    }
}

/// Classifies when a setting change takes effect.
///
/// - When the server is running: `difficulty` and `gamemode` are `[live]`;
///   a pending change to any other key is `[restart]`, otherwise `[next start]`.
/// - When the server is stopped: all keys take effect on `[next start]`.
pub fn classify_apply_mode(key: SettingKey, running: bool, pending: bool) -> ApplyMode {
    if !running {
        return ApplyMode::NextStart;
    }
    if key.supports_live_apply() {
        ApplyMode::Live
    } else if pending {
        ApplyMode::Restart
    } else {
        ApplyMode::NextStart
    }
}

/// Strictly validates a raw setting value before writing `server.properties`.
pub fn validate_setting(key: SettingKey, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    match key {
        SettingKey::Difficulty => {
            let lower = trimmed.to_ascii_lowercase();
            if DIFFICULTIES.contains(&lower.as_str()) {
                Ok(lower)
            } else {
                Err(format!(
                    "Invalid difficulty {raw:?}: expected one of {}",
                    DIFFICULTIES.join(", ")
                ))
            }
        }
        SettingKey::GameMode => {
            let lower = trimmed.to_ascii_lowercase();
            if GAMEMODES.contains(&lower.as_str()) {
                Ok(lower)
            } else {
                Err(format!(
                    "Invalid gamemode {raw:?}: expected one of {}",
                    GAMEMODES.join(", ")
                ))
            }
        }
        SettingKey::MaxPlayers => validate_range(key, trimmed, 1, 100),
        SettingKey::Port => validate_range(key, trimmed, 1024, 65535),
        SettingKey::ViewDistance | SettingKey::SimulationDistance => {
            validate_range(key, trimmed, 2, 32)
        }
        SettingKey::OnlineMode | SettingKey::AllowCheats | SettingKey::WhiteList => {
            match trimmed.to_ascii_lowercase().as_str() {
                "true" => Ok("true".to_owned()),
                "false" => Ok("false".to_owned()),
                _ => Err(format!(
                    "Invalid value {raw:?} for {}: expected true or false",
                    key.property_key()
                )),
            }
        }
        SettingKey::Motd => {
            if raw.contains('\n') || raw.contains('\r') {
                Err("MOTD must be a single line".to_owned())
            } else {
                Ok(raw.to_owned())
            }
        }
    }
}

fn validate_range(key: SettingKey, raw: &str, min: i32, max: i32) -> Result<String, String> {
    let val = raw.parse::<i32>().map_err(|_| {
        format!(
            "Invalid value {raw:?} for {}: expected an integer in {min}..={max}",
            key.property_key()
        )
    })?;
    if !(min..=max).contains(&val) {
        return Err(format!(
            "Invalid value {val} for {}: must be in {min}..={max}",
            key.property_key()
        ));
    }
    Ok(val.to_string())
}

/// Reads raw `server.properties` entries from `dir`, returning an empty map if absent.
pub fn read_properties_map(dir: &Path) -> BTreeMap<String, String> {
    let path = dir.join(PROPERTIES_FILE);
    std::fs::read_to_string(path)
        .map(|text| properties::parse(&text))
        .unwrap_or_default()
}

/// Returns the effective value for `key` from `map`, falling back to Inclusive defaults.
pub fn current_value(map: &BTreeMap<String, String>, key: SettingKey) -> String {
    map.get(key.property_key())
        .cloned()
        .unwrap_or_else(|| key.default_value().to_owned())
}

/// Updates `server.properties` atomically while preserving comments, blank lines,
/// line order, and untouched keys.
pub fn update_properties_atomic(
    path: &Path,
    updates: &BTreeMap<String, String>,
) -> Result<(), String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            String::from("#Minecraft server properties\n")
        }
        Err(e) => return Err(format!("Cannot read {}: {e}", path.display())),
    };

    let updated = apply_property_updates(&existing, updates);

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }

    let tmp_name = format!(
        ".{}.tmp-{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(PROPERTIES_FILE),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        let mut file = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("Cannot create {}: {e}", tmp_path.display()))?;
        file.write_all(updated.as_bytes())
            .map_err(|e| format!("Cannot write {}: {e}", tmp_path.display()))?;
        file.sync_all()
            .map_err(|e| format!("Cannot sync {}: {e}", tmp_path.display()))?;
    }
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("Cannot replace {}: {e}", path.display()))?;
    Ok(())
}

/// Pure text transformation used by [`update_properties_atomic`].
pub fn apply_property_updates(existing: &str, updates: &BTreeMap<String, String>) -> String {
    let mut remaining = updates.clone();
    let mut out = String::with_capacity(existing.len() + 64);

    for line in existing.split_inclusive('\n') {
        let stripped = line.strip_suffix('\n').unwrap_or(line);
        let cr = stripped.ends_with('\r');
        let content = stripped.strip_suffix('\r').unwrap_or(stripped);
        let ending = if line.ends_with('\n') {
            if cr { "\r\n" } else { "\n" }
        } else {
            ""
        };

        let trimmed = content.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
            out.push_str(line);
            continue;
        }

        if let Some(key) = extract_property_key(trimmed)
            && let Some(new_val) = remaining.remove(&key)
        {
            out.push_str(&escape_key(&key));
            out.push('=');
            out.push_str(&escape_value(&new_val));
            out.push_str(ending);
            continue;
        }
        out.push_str(line);
    }

    if !remaining.is_empty() {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        for (key, value) in remaining {
            out.push_str(&escape_key(&key));
            out.push('=');
            out.push_str(&escape_value(&value));
            out.push('\n');
        }
    }
    out
}

fn extract_property_key(trimmed_line: &str) -> Option<String> {
    let mut escaped = false;
    for (i, c) in trimmed_line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '=' | ':' | ' ' | '\t' => {
                let raw_key = &trimmed_line[..i];
                return Some(raw_key.replace("\\ ", " ").replace("\\:", ":"));
            }
            _ => {}
        }
    }
    None
}

fn escape_key(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(' ', "\\ ")
        .replace('=', "\\=")
        .replace(':', "\\:")
}

fn escape_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, c) in s.chars().enumerate() {
        match c {
            ' ' if i == 0 => out.push_str("\\ "),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\\' => out.push_str("\\\\"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_comments_and_untouched_keys() {
        let original = "\
# Custom header comment
motd=Friends Realm

# Keep this note
max-players=16
online-mode=false
custom-key=keep-me
";
        let mut updates = BTreeMap::new();
        updates.insert("max-players".to_owned(), "24".to_owned());
        updates.insert("allow-cheats".to_owned(), "true".to_owned());

        let result = apply_property_updates(original, &updates);
        assert!(result.contains("# Custom header comment\n"));
        assert!(result.contains("# Keep this note\n"));
        assert!(result.contains("motd=Friends Realm\n"));
        assert!(result.contains("max-players=24\n"));
        assert!(result.contains("online-mode=false\n"));
        assert!(result.contains("custom-key=keep-me\n"));
        assert!(result.contains("allow-cheats=true\n"));
    }

    #[test]
    fn atomic_update_writes_and_preserves_file() {
        let dir = std::env::temp_dir().join(format!("soulshale-props-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PROPERTIES_FILE);
        std::fs::write(&path, "# Top comment\nmax-players=16\nmotd=Hello\n").unwrap();

        let mut updates = BTreeMap::new();
        updates.insert("max-players".to_owned(), "24".to_owned());
        update_properties_atomic(&path, &updates).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "# Top comment\nmax-players=24\nmotd=Hello\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_strictly() {
        assert_eq!(
            validate_setting(SettingKey::Difficulty, "Hard").unwrap(),
            "hard"
        );
        assert!(validate_setting(SettingKey::Difficulty, "hardcore").is_err());

        assert_eq!(
            validate_setting(SettingKey::GameMode, "creative").unwrap(),
            "creative"
        );
        assert!(validate_setting(SettingKey::GameMode, "god").is_err());

        assert_eq!(
            validate_setting(SettingKey::MaxPlayers, "24").unwrap(),
            "24"
        );
        assert!(validate_setting(SettingKey::MaxPlayers, "0").is_err());
        assert!(validate_setting(SettingKey::MaxPlayers, "101").is_err());
        assert!(validate_setting(SettingKey::MaxPlayers, "abc").is_err());

        assert_eq!(
            validate_setting(SettingKey::Port, "25565").unwrap(),
            "25565"
        );
        assert!(validate_setting(SettingKey::Port, "80").is_err());
        assert!(validate_setting(SettingKey::Port, "70000").is_err());

        assert_eq!(
            validate_setting(SettingKey::ViewDistance, "12").unwrap(),
            "12"
        );
        assert!(validate_setting(SettingKey::ViewDistance, "1").is_err());
        assert!(validate_setting(SettingKey::ViewDistance, "33").is_err());

        assert_eq!(
            validate_setting(SettingKey::OnlineMode, "false").unwrap(),
            "false"
        );
        assert_eq!(
            validate_setting(SettingKey::AllowCheats, "true").unwrap(),
            "true"
        );
        assert!(validate_setting(SettingKey::OnlineMode, "yes").is_err());
        assert!(validate_setting(SettingKey::AllowCheats, "1").is_err());
        assert!(validate_setting(SettingKey::WhiteList, "off").is_err());
    }

    #[test]
    fn classifies_live_vs_restart_vs_next_start() {
        // Running server
        assert_eq!(
            classify_apply_mode(SettingKey::Difficulty, true, false),
            ApplyMode::Live
        );
        assert_eq!(
            classify_apply_mode(SettingKey::GameMode, true, true),
            ApplyMode::Live
        );
        assert_eq!(
            classify_apply_mode(SettingKey::MaxPlayers, true, true),
            ApplyMode::Restart
        );
        assert_eq!(
            classify_apply_mode(SettingKey::MaxPlayers, true, false),
            ApplyMode::NextStart
        );
        assert_eq!(
            classify_apply_mode(SettingKey::OnlineMode, true, false),
            ApplyMode::NextStart
        );

        // Stopped server
        assert_eq!(
            classify_apply_mode(SettingKey::Difficulty, false, false),
            ApplyMode::NextStart
        );
        assert_eq!(
            classify_apply_mode(SettingKey::MaxPlayers, false, true),
            ApplyMode::NextStart
        );
    }

    #[test]
    fn cycles_values_cleanly() {
        assert_eq!(
            SettingKey::Difficulty.cycle("easy", 1).as_deref(),
            Some("normal")
        );
        assert_eq!(
            SettingKey::Difficulty.cycle("peaceful", -1).as_deref(),
            Some("hard")
        );
        assert_eq!(
            SettingKey::OnlineMode.cycle("false", 1).as_deref(),
            Some("true")
        );
        assert_eq!(
            SettingKey::MaxPlayers.cycle("100", 1).as_deref(),
            Some("100")
        );
        assert_eq!(
            SettingKey::MaxPlayers.cycle("16", -1).as_deref(),
            Some("15")
        );
        assert_eq!(SettingKey::Motd.cycle("Hello", 1), None);
    }
}
