//! LAN join address detection, Minecraft-friendly formatting, and clipboard copy.

use std::io::Write as _;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::process::{Command, Stdio};

/// Default Minecraft Java Edition port, omitted from pasted addresses.
pub const DEFAULT_PORT: u16 = 25565;

/// Detects the machine's outbound LAN IP without sending a packet.
///
/// Connects a UDP socket to the RFC 5737 documentation address `192.0.2.1:9`
/// and reads back the kernel-selected local address. Filters out unspecified
/// (`0.0.0.0` / `::`) and loopback addresses, falling back to `127.0.0.1`.
pub fn detect_lan_ip() -> IpAddr {
    detect_lan_ip_with(|| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        socket.local_addr().ok().map(|addr| addr.ip())
    })
}

/// Inner helper for [`detect_lan_ip`], testable with a custom probe.
pub fn detect_lan_ip_with(probe: impl FnOnce() -> Option<IpAddr>) -> IpAddr {
    match probe() {
        Some(ip) if !ip.is_unspecified() && !ip.is_loopback() => ip,
        _ => IpAddr::V4(Ipv4Addr::LOCALHOST),
    }
}

/// Formats a join address for direct pasting into Minecraft Multiplayer.
///
/// Omits the port when it is the default `25565`. Brackets IPv6 addresses when
/// a non-default port is appended.
pub fn format_join_addr(ip: IpAddr, port: u16) -> String {
    if port == DEFAULT_PORT {
        ip.to_string()
    } else if ip.is_ipv6() {
        format!("[{ip}]:{port}")
    } else {
        format!("{ip}:{port}")
    }
}

/// Returns a short honest scope label for an IP address.
pub fn address_label(ip: IpAddr) -> &'static str {
    if ip.is_loopback() {
        "local only"
    } else {
        "LAN"
    }
}

/// Copies `text` to the system clipboard using the platform's standard utility.
///
/// - macOS: `pbcopy`
/// - Linux / BSD: `wl-copy`, then `xclip -selection clipboard`, then `xsel --clipboard --input`
/// - Windows: `clip`
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else if cfg!(target_os = "windows") {
        &[("clip", &[])]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };

    let mut errors = Vec::new();
    for (program, args) in candidates {
        match run_clipboard_tool(program, args, text) {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(format!("{program}: {e}")),
        }
    }
    Err(format!(
        "No clipboard utility available ({}). Copy manually: {text}",
        errors.join("; ")
    ))
}

fn run_clipboard_tool(program: &str, args: &[&str], text: &str) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("exited with {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv6Addr;

    #[test]
    fn formats_default_port_without_suffix() {
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42));
        assert_eq!(format_join_addr(ip, 25565), "192.168.1.42");
    }

    #[test]
    fn formats_non_default_port_with_suffix() {
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42));
        assert_eq!(format_join_addr(ip, 25566), "192.168.1.42:25566");
    }

    #[test]
    fn brackets_ipv6_with_non_default_port() {
        let ip = IpAddr::V6(Ipv6Addr::LOCALHOST);
        assert_eq!(format_join_addr(ip, 25565), "::1");
        assert_eq!(format_join_addr(ip, 25566), "[::1]:25566");
    }

    #[test]
    fn lan_ip_fallback_filters_unspecified_and_loopback() {
        let lan = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 12));
        assert_eq!(detect_lan_ip_with(|| Some(lan)), lan);
        assert_eq!(
            detect_lan_ip_with(|| Some(IpAddr::V4(Ipv4Addr::UNSPECIFIED))),
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        );
        assert_eq!(
            detect_lan_ip_with(|| Some(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        );
        assert_eq!(detect_lan_ip_with(|| None), IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
}
