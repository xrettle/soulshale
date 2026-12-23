//! Pure-Rust Eaglercraft `.epk` (v2 `EAGPKG$$`) world archive extractor.
//!
//! Safely extracts world files into the target server folder (rejecting path
//! traversal) and reports the archive header and `level.dat` compatibility.

use std::io::{self, Cursor, Read as _};
use std::path::{Component, Path, PathBuf};

use flate2::read::{GzDecoder, ZlibDecoder};

const MAGIC: &[u8; 8] = b"EAGPKG$$";
const MAX_ENTRIES: usize = 100_000;
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// Metadata reported after extracting an `.epk` archive.
#[derive(Clone, Debug)]
pub struct EpkSummary {
    pub version: String,
    pub archive_name: String,
    pub file_type: String,
    pub files_written: usize,
    pub bytes_written: u64,
    pub has_level_dat: bool,
    pub legacy_warning: Option<String>,
}

/// Extracts an `.epk` file from `epk_path` into `target_dir`.
pub fn extract_epk(epk_path: &Path, target_dir: &Path) -> Result<EpkSummary, String> {
    let data =
        std::fs::read(epk_path).map_err(|e| format!("Cannot read {}: {e}", epk_path.display()))?;
    extract_epk_bytes(&data, target_dir)
}

/// Extracts raw `.epk` archive bytes into `target_dir`.
pub fn extract_epk_bytes(data: &[u8], target_dir: &Path) -> Result<EpkSummary, String> {
    let mut cursor = Cursor::new(data);

    let mut magic = [0u8; 8];
    cursor
        .read_exact(&mut magic)
        .map_err(|_| "File is too small to be an Eaglercraft .epk archive".to_owned())?;
    if &magic != MAGIC {
        return Err("Invalid .epk header: expected EAGPKG$$ (v2 Eaglercraft archive)".to_owned());
    }

    let version = read_u8_string(&mut cursor)?;
    let archive_name = read_u8_string(&mut cursor)?;
    let _comment = read_u16_string(&mut cursor)?;
    let _timestamp = read_i64_be(&mut cursor)?;
    let _num_files = read_u32_be(&mut cursor)?;

    let mut comp = [0u8; 1];
    cursor
        .read_exact(&mut comp)
        .map_err(|_| "Truncated .epk header (missing compression byte)".to_owned())?;

    let pos = usize::try_from(cursor.position()).unwrap_or(data.len());
    let payload = data.get(pos..).unwrap_or(&[]);

    // Strip optional trailing `:::YEE:>` EOF marker if present.
    let payload = payload.strip_suffix(b":::YEE:>").unwrap_or(payload);

    let mut decompressed = Vec::new();
    match comp[0] {
        b'G' => {
            GzDecoder::new(payload)
                .read_to_end(&mut decompressed)
                .map_err(|e| format!("Failed to decompress gzip .epk payload: {e}"))?;
        }
        b'Z' => {
            ZlibDecoder::new(payload)
                .read_to_end(&mut decompressed)
                .map_err(|e| format!("Failed to decompress zlib .epk payload: {e}"))?;
        }
        b'0' => decompressed.extend_from_slice(payload),
        other => {
            return Err(format!(
                "Unsupported .epk compression marker: 0x{other:02X}"
            ));
        }
    }

    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("Cannot create {}: {e}", target_dir.display()))?;

    let mut inner = Cursor::new(decompressed.as_slice());
    let mut file_type = String::new();
    let mut files_written = 0usize;
    let mut bytes_written = 0u64;
    let mut has_level_dat = false;

    for _ in 0..MAX_ENTRIES {
        let mut tag = [0u8; 4];
        match inner.read_exact(&mut tag) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("Read error inside .epk stream: {e}")),
        }
        match &tag {
            b"HEAD" => {
                let key = read_u8_string(&mut inner)?;
                let len = read_u32_be(&mut inner)?;
                let bytes = read_bytes(&mut inner, len)?;
                if key == "file-type" {
                    file_type = String::from_utf8_lossy(&bytes).into_owned();
                }
            }
            b"FILE" => {
                let raw_path = read_u8_string(&mut inner)?;
                let len = read_u32_be(&mut inner)?;
                let contents = read_bytes(&mut inner, len)?;
                let rel = sanitize_rel_path(&raw_path)?;
                if rel.as_os_str().is_empty() {
                    continue;
                }
                if rel.file_name().and_then(|n| n.to_str()) == Some("level.dat") {
                    has_level_dat = true;
                }
                let dest = target_dir.join(&rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
                }
                std::fs::write(&dest, &contents)
                    .map_err(|e| format!("Cannot write {}: {e}", dest.display()))?;
                files_written += 1;
                bytes_written += u64::try_from(contents.len()).unwrap_or(0);
            }
            b"END$" => break,
            _ => {
                // Unknown marker: stop gracefully so already-extracted files remain intact.
                break;
            }
        }
    }

    let legacy_warning = match file_type.as_str() {
        "epk/world152" => Some(
            "Archive reports epk/world152 (Minecraft 1.5.2). Soulshale upgrades from 1.12+ (data version 1139); convert through Vanilla 1.12+ first if loading fails.".to_owned(),
        ),
        "epk/world188" => Some(
            "Archive reports epk/world188 (Minecraft 1.8.8). Soulshale upgrades from 1.12+ (data version 1139); convert through Vanilla 1.12+ first if loading fails.".to_owned(),
        ),
        _ => None,
    };

    Ok(EpkSummary {
        version,
        archive_name,
        file_type,
        files_written,
        bytes_written,
        has_level_dat,
        legacy_warning,
    })
}

/// Validates and normalizes an archive entry path, rejecting absolute paths and `..`.
pub fn sanitize_rel_path(raw: &str) -> Result<PathBuf, String> {
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Unsafe path inside .epk archive: {raw:?}"));
            }
        }
    }
    Ok(out)
}

fn read_u8_string(r: &mut impl io::Read) -> Result<String, String> {
    let mut len = [0u8; 1];
    r.read_exact(&mut len)
        .map_err(|_| "Unexpected EOF reading string length".to_owned())?;
    let mut buf = vec![0u8; usize::from(len[0])];
    r.read_exact(&mut buf)
        .map_err(|_| "Unexpected EOF reading string bytes".to_owned())?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn read_u16_string(r: &mut impl io::Read) -> Result<String, String> {
    let mut len = [0u8; 2];
    r.read_exact(&mut len)
        .map_err(|_| "Unexpected EOF reading comment length".to_owned())?;
    let count = usize::from(u16::from_be_bytes(len));
    let mut buf = vec![0u8; count];
    r.read_exact(&mut buf)
        .map_err(|_| "Unexpected EOF reading comment bytes".to_owned())?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn read_u32_be(r: &mut impl io::Read) -> Result<u32, String> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf)
        .map_err(|_| "Unexpected EOF reading u32".to_owned())?;
    Ok(u32::from_be_bytes(buf))
}

fn read_i64_be(r: &mut impl io::Read) -> Result<i64, String> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf)
        .map_err(|_| "Unexpected EOF reading i64".to_owned())?;
    Ok(i64::from_be_bytes(buf))
}

fn read_bytes(r: &mut impl io::Read, len: u32) -> Result<Vec<u8>, String> {
    let len_u64 = u64::from(len);
    if len_u64 > MAX_ENTRY_BYTES {
        return Err(format!("Entry too large in .epk archive ({len_u64} bytes)"));
    }
    let size = usize::try_from(len).map_err(|_| "Entry length overflow".to_owned())?;
    let mut buf = vec![0u8; size];
    r.read_exact(&mut buf)
        .map_err(|_| "Unexpected EOF reading entry payload".to_owned())?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write as _;

    fn build_epk(file_type: &str, entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut inner = Vec::new();
        inner.extend_from_slice(b"HEAD");
        inner.push(9);
        inner.extend_from_slice(b"file-type");
        let ft = file_type.as_bytes();
        inner.extend_from_slice(&u32::try_from(ft.len()).unwrap().to_be_bytes());
        inner.extend_from_slice(ft);

        for (name, data) in entries {
            inner.extend_from_slice(b"FILE");
            let nb = name.as_bytes();
            inner.push(u8::try_from(nb.len()).unwrap());
            inner.extend_from_slice(nb);
            inner.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
            inner.extend_from_slice(data);
        }
        inner.extend_from_slice(b"END$");

        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&inner).unwrap();
        let compressed = gz.finish().unwrap();

        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        let ver = b"ver2.0";
        out.push(u8::try_from(ver.len()).unwrap());
        out.extend_from_slice(ver);
        let arch = b"world.epk";
        out.push(u8::try_from(arch.len()).unwrap());
        out.extend_from_slice(arch);
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0i64.to_be_bytes());
        out.extend_from_slice(&u32::try_from(entries.len()).unwrap().to_be_bytes());
        out.push(b'G');
        out.extend_from_slice(&compressed);
        out.extend_from_slice(b":::YEE:>");
        out
    }

    #[test]
    fn extracts_valid_epk_archive() {
        let dir = std::env::temp_dir().join(format!("soulshale-epk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let epk = build_epk(
            "epk/world262",
            &[
                ("level.dat", b"fake-level"),
                ("region/r.0.0.mca", b"fake-region"),
            ],
        );
        let summary = extract_epk_bytes(&epk, &dir).unwrap();
        assert_eq!(summary.files_written, 2);
        assert!(summary.has_level_dat);
        assert!(summary.legacy_warning.is_none());
        assert_eq!(std::fs::read(dir.join("level.dat")).unwrap(), b"fake-level");
        assert_eq!(
            std::fs::read(dir.join("region/r.0.0.mca")).unwrap(),
            b"fake-region"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn warns_on_legacy_188_epk() {
        let dir = std::env::temp_dir().join(format!("soulshale-epk-188-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let epk = build_epk("epk/world188", &[("level.dat", b"old")]);
        let summary = extract_epk_bytes(&epk, &dir).unwrap();
        assert!(summary.legacy_warning.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_traversal() {
        assert!(sanitize_rel_path("../evil.dat").is_err());
        assert!(sanitize_rel_path("/etc/passwd").is_err());
        assert!(sanitize_rel_path("region/../../oops").is_err());
        assert_eq!(
            sanitize_rel_path("region/r.0.0.mca").unwrap(),
            PathBuf::from("region/r.0.0.mca")
        );
    }

    #[test]
    fn rejects_non_epk_header() {
        let dir = std::env::temp_dir().join(format!("soulshale-epk-bad-{}", std::process::id()));
        assert!(extract_epk_bytes(b"not an epk file", &dir).is_err());
    }
}
