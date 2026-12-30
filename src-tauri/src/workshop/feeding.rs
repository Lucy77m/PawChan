// pattern: Mixed (pure classification plus bounded reads)
//! What happens to a file dropped on the pet. Files are only ever read: nothing is moved,
//! changed or deleted, and nothing leaves the machine until the person confirms.

use serde::Serialize;
use std::io::Read;
use std::path::Path;

pub const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 1024 * 1024;
/// How much of a document goes into the message.
pub const MAX_TEXT_CHARS: usize = 6000;

const IMAGE: &[&str] = &["bmp", "gif", "jpeg", "jpg", "png", "webp"];
const TEXT: &[&str] = &[
    "c", "cpp", "css", "csv", "go", "h", "html", "java", "js", "json", "log", "markdown", "md",
    "py", "rs", "sh", "sql", "toml", "ts", "tsv", "tsx", "txt", "xml", "yaml", "yml",
];
const CHARACTER: &[&str] = &["vrm", "zip"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum FeedingKind {
    Image,
    Text,
    /// A model or character package; it goes through the community import wizard.
    Character,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct FeedingOffer {
    pub path: String,
    pub name: String,
    pub kind: FeedingKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct FeedingText {
    pub name: String,
    pub content: String,
    pub truncated: bool,
}

/// Credentials must not be fed to a model by accident.
fn looks_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with(".env")
        || ["credentials", "secret", "id_rsa", "id_ed25519"]
            .iter()
            .any(|marker| name.contains(marker))
}

fn holds_rig(folder: &Path) -> bool {
    if folder.join("rig.json").is_file() {
        return true;
    }
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.path().join("rig.json").is_file())
    })
}

pub fn classify(path: &Path) -> FeedingKind {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return FeedingKind::Unsupported;
    };
    if path.is_dir() {
        return if holds_rig(path) {
            FeedingKind::Character
        } else {
            FeedingKind::Unsupported
        };
    }
    if !path.is_file() || looks_secret(name) {
        return FeedingKind::Unsupported;
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let extension = extension.as_str();
    if IMAGE.contains(&extension) {
        FeedingKind::Image
    } else if TEXT.contains(&extension) {
        FeedingKind::Text
    } else if CHARACTER.contains(&extension) {
        FeedingKind::Character
    } else {
        FeedingKind::Unsupported
    }
}

pub fn offer(path: &Path) -> FeedingOffer {
    FeedingOffer {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        kind: classify(path),
    }
}

/// Reads a file of the expected kind, refusing anything larger than `limit`.
pub fn read_bounded(path: &Path, expected: FeedingKind, limit: u64) -> Result<Vec<u8>, String> {
    if classify(path) != expected {
        return Err("This file cannot be fed".to_string());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("This file is too large to feed".to_string());
    }
    Ok(bytes)
}

pub fn read_text(path: &Path) -> Result<FeedingText, String> {
    let bytes = read_bounded(path, FeedingKind::Text, MAX_TEXT_BYTES)?;
    if bytes.contains(&0) {
        return Err("This file is not plain text".to_string());
    }
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let cut = text.char_indices().nth(MAX_TEXT_CHARS).map(|(end, _)| end);
    Ok(FeedingText {
        name: offer(path).name,
        content: text[..cut.unwrap_or(text.len())].to_string(),
        truncated: cut.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_files_are_routed_by_kind_and_never_changed() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, content: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, content).unwrap();
            path
        };
        assert_eq!(classify(&file("cat.PNG", b"x")), FeedingKind::Image);
        assert_eq!(classify(&file("notes.md", b"x")), FeedingKind::Text);
        assert_eq!(classify(&file("girl.vrm", b"x")), FeedingKind::Character);
        assert_eq!(classify(&file("tool.exe", b"x")), FeedingKind::Unsupported);
        assert_eq!(
            classify(&file(".env.local", b"x")),
            FeedingKind::Unsupported
        );
        assert_eq!(
            classify(&file("credentials.json", b"x")),
            FeedingKind::Unsupported
        );
        assert_eq!(
            classify(&dir.path().join("missing.txt")),
            FeedingKind::Unsupported
        );
        assert_eq!(classify(dir.path()), FeedingKind::Unsupported);
        let pack = dir.path().join("pack");
        std::fs::create_dir(&pack).unwrap();
        std::fs::write(pack.join("rig.json"), b"{}").unwrap();
        assert_eq!(classify(&pack), FeedingKind::Character);

        let long = file("long.txt", "字".repeat(MAX_TEXT_CHARS + 5).as_bytes());
        let text = read_text(&long).unwrap();
        assert_eq!(text.content.chars().count(), MAX_TEXT_CHARS);
        assert!(text.truncated);
        assert!(long.is_file());
        assert!(read_text(&file("binary.log", b"a\0b")).is_err());
        assert!(read_bounded(&long, FeedingKind::Text, 3).is_err());
        assert!(read_bounded(&long, FeedingKind::Image, MAX_IMAGE_BYTES).is_err());
    }
}
