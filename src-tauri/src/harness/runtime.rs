// pattern: Imperative Shell
//! Runtime discovery file and loopback auth token management.
use crate::harness::protocol::{
    HarnessRuntimeInfo, RUNTIME_DIR_NAME, RUNTIME_FILE_NAME, PROTOCOL_VERSION,
};
use rand::RngCore;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn runtime_file_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(RUNTIME_DIR_NAME).join(RUNTIME_FILE_NAME)
}

/// A 32-byte random bearer token encoded as 64 lowercase hex characters.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let mut token = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(token, "{byte:02x}");
    }
    token
}

pub fn write_runtime_info(path: &Path, info: &HarnessRuntimeInfo) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = serde_json::to_vec_pretty(info)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let temp_path = path.with_extension(format!("tmp-{}", std::process::id()));
    write_private(&temp_path, &payload)?;
    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    Ok(())
}

/// Writes a file only the current user can read; on Unix the token must not be world-readable.
#[cfg(unix)]
fn write_private(path: &Path, payload: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(payload)
}

#[cfg(not(unix))]
fn write_private(path: &Path, payload: &[u8]) -> io::Result<()> {
    fs::write(path, payload)
}

pub fn remove_runtime_info(path: &Path) {
    let _ = fs::remove_file(path);
}

pub fn build_runtime_info(port: u16, token: String) -> HarnessRuntimeInfo {
    HarnessRuntimeInfo {
        protocol_version: PROTOCOL_VERSION,
        port,
        token,
        pid: std::process::id(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_32_random_bytes_as_hex() {
        let first = generate_token();
        let second = generate_token();
        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn runtime_file_is_written_atomically_and_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = runtime_file_path(directory.path());
        assert!(path.ends_with("harness/runtime.json") || path.ends_with("harness\\runtime.json"));

        let first = build_runtime_info(40123, "a".repeat(64));
        write_runtime_info(&path, &first).unwrap();
        let loaded: HarnessRuntimeInfo =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(loaded, first);
        assert_eq!(loaded.protocol_version, PROTOCOL_VERSION);

        let second = build_runtime_info(40124, "b".repeat(64));
        write_runtime_info(&path, &second).unwrap();
        let reloaded: HarnessRuntimeInfo =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(reloaded, second);

        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name() != "runtime.json")
            .collect();
        assert!(leftovers.is_empty());

        remove_runtime_info(&path);
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn runtime_file_is_readable_only_by_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = runtime_file_path(directory.path());
        write_runtime_info(&path, &build_runtime_info(40123, "c".repeat(64))).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
