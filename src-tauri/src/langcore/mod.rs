// pattern: Mixed (pure pack validation + staged filesystem shell)
//! Clean-room reader and local library for community LangCore 2D packs.
//!
//! Only the public data layout is read: `rig.json` plus layered PNG files under
//! `parts/`. No renderer source from any AGPL project was consulted. Packs are
//! usually CC BY-NC-ND, so nothing ships with PawChan; users import their own
//! copy after confirming the author and license.
use crate::error::{KokoroError, KokoroResult};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Metadata};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) mod bundled;

pub const LIBRARY_DIR: &str = "langcore_models";
const SELECTION_DIR: &str = "langcore";
const SELECTION_FILE: &str = "selection.json";
const RIG_FILE: &str = "rig.json";
const META_FILE: &str = "pack.json";
const MANIFEST_FILE: &str = "langcore.json";
const INFO_FILE: &str = "info.json";
const PARTS_DIR: &str = "parts";
/// Many packs state their terms only in a license file next to `rig.json`.
const NOTICE_FILES: [&str; 3] = ["LICENSE.md", "LICENSE.txt", "LICENSE"];

pub(crate) const MAX_PACK_BYTES: u64 = 128 * 1024 * 1024;
const MAX_PART_BYTES: u64 = 8 * 1024 * 1024;
const MAX_JSON_BYTES: u64 = 512 * 1024;
const MAX_PARTS: usize = 256;
const MAX_CANVAS: u64 = 8192;
const MAX_PART_EDGE: u32 = 4096;
/// Decoded textures live on the GPU as RGBA, so cap the total pixel count.
const MAX_TOTAL_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 4096;
const MAX_SEARCH_DEPTH: usize = 4;
const MAX_TEXT_CHARS: usize = 128;
const MAX_NOTICE_BYTES: u64 = 32 * 1024;

static LIBRARY_WRITE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackMeta {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// Verbatim license file, stored next to the model rather than in `pack.json`.
    #[serde(skip)]
    pub notice: Option<String>,
}

#[derive(Debug)]
pub struct LangcorePack {
    /// Rig with every `src` rewritten to `parts/<file>`.
    pub rig: Value,
    pub meta: PackMeta,
    pub parts: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, specta::Type)]
pub struct LangcoreModelInfo {
    pub id: String,
    pub name: String,
    pub author: Option<String>,
    pub license: Option<String>,
    pub part_count: u32,
    pub canvas_width: u32,
    pub canvas_height: u32,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
pub struct LangcoreRig {
    pub info: LangcoreModelInfo,
    pub rig_json: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Selection {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    bindings: BTreeMap<String, String>,
}

fn invalid(message: &str) -> KokoroError {
    KokoroError::Validation(message.to_owned())
}

pub(crate) fn is_valid_model_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_safe_part_name(name: &str) -> bool {
    name.len() <= 96
        && name.to_ascii_lowercase().ends_with(".png")
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Packs write `src` either as `parts/x.png` or `./characters/<id>/parts/x.png`.
/// Only the file name below `parts/` is honoured; anything else is rejected.
fn part_file_name(src: &str) -> KokoroResult<String> {
    let normalized = src.replace('\\', "/");
    let (parent, file) = normalized
        .rsplit_once('/')
        .unwrap_or(("", normalized.as_str()));
    let folder = parent.rsplit('/').next().unwrap_or_default();
    if folder != PARTS_DIR || !is_safe_part_name(file) {
        return Err(invalid("LangCore rig references a file outside parts/"));
    }
    Ok(file.to_owned())
}

fn dimension(rig: &Map<String, Value>, key: &str) -> KokoroResult<u32> {
    rig.get(key)
        .and_then(Value::as_u64)
        .filter(|value| (1..=MAX_CANVAS).contains(value))
        .map(|value| value as u32)
        .ok_or_else(|| invalid("LangCore rig has an invalid canvas size"))
}

fn finite(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
}

/// Validate the rig and rewrite part paths. Returns the referenced file names.
pub(crate) fn normalize_rig(mut rig: Value) -> KokoroResult<(Value, BTreeSet<String>)> {
    let object = rig
        .as_object_mut()
        .ok_or_else(|| invalid("LangCore rig must be a JSON object"))?;
    dimension(object, "canvasWidth")?;
    dimension(object, "canvasHeight")?;
    let parts = object
        .get_mut("parts")
        .and_then(Value::as_array_mut)
        .filter(|parts| !parts.is_empty() && parts.len() <= MAX_PARTS)
        .ok_or_else(|| invalid("LangCore rig needs between 1 and 256 parts"))?;
    let mut ids = BTreeSet::new();
    let mut files = BTreeSet::new();
    for part in parts {
        let part = part
            .as_object_mut()
            .ok_or_else(|| invalid("LangCore part must be an object"))?;
        let id = part
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.len() <= 96)
            .ok_or_else(|| invalid("LangCore part is missing its id"))?
            .to_owned();
        if !ids.insert(id) {
            return Err(invalid("LangCore rig repeats a part id"));
        }
        let bounds = part.get("bounds").and_then(Value::as_object);
        let read = |key: &str| finite(bounds.and_then(|bounds| bounds.get(key)));
        match (read("x"), read("y"), read("w"), read("h")) {
            (Some(_), Some(_), Some(w), Some(h)) if w > 0.0 && h > 0.0 => {}
            _ => return Err(invalid("LangCore part has invalid bounds")),
        }
        let file = part_file_name(
            part.get("src")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("LangCore part is missing src"))?,
        )?;
        part.insert("src".into(), Value::String(format!("{PARTS_DIR}/{file}")));
        files.insert(file);
    }
    Ok((rig, files))
}

/// Width and height from a PNG header.
fn png_size(bytes: &[u8]) -> KokoroResult<(u32, u32)> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return Err(invalid("LangCore parts must be PNG images"));
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 || width > MAX_PART_EDGE || height > MAX_PART_EDGE {
        return Err(invalid("LangCore part image is too large"));
    }
    Ok((width, height))
}

fn check_parts(parts: &BTreeMap<String, Vec<u8>>) -> KokoroResult<()> {
    let mut pixels = 0_u64;
    let mut bytes = 0_u64;
    for data in parts.values() {
        let (width, height) = png_size(data)?;
        pixels += u64::from(width) * u64::from(height);
        bytes += data.len() as u64;
    }
    if pixels > MAX_TOTAL_PIXELS || bytes > MAX_PACK_BYTES {
        return Err(invalid("LangCore pack is too large"));
    }
    Ok(())
}

fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(|value| {
            value
                .trim()
                .chars()
                .take(MAX_TEXT_CHARS)
                .collect::<String>()
        })
        .filter(|value| !value.is_empty())
}

/// Read attribution from `pack.json` / `langcore.json`. The nearest file wins.
fn merge_meta(meta: &mut PackMeta, bytes: &[u8]) {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return;
    };
    let localized = value.get("i18n").and_then(|i18n| {
        ["en", "zh-CN"]
            .iter()
            .find_map(|locale| text(i18n.get(locale).and_then(|entry| entry.get("name"))))
    });
    meta.name = meta
        .name
        .take()
        .or(localized)
        .or_else(|| text(value.get("name")));
    meta.author = meta.author.take().or_else(|| text(value.get("author")));
    meta.license = meta.license.take().or_else(|| text(value.get("license")));
}

fn notice_text(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn finish_pack(
    rig_bytes: &[u8],
    mut meta: PackMeta,
    parts: BTreeMap<String, Vec<u8>>,
    rig: Value,
) -> KokoroResult<LangcorePack> {
    if meta.name.is_none() {
        meta.name = serde_json::from_slice::<Value>(rig_bytes)
            .ok()
            .and_then(|raw| text(raw.get("modelName")));
    }
    check_parts(&parts)?;
    Ok(LangcorePack { rig, meta, parts })
}

fn parse_rig(bytes: &[u8]) -> KokoroResult<(Value, BTreeSet<String>)> {
    let raw: Value = serde_json::from_slice(bytes)
        .map_err(|_| invalid("LangCore rig.json is not valid JSON"))?;
    normalize_rig(raw)
}

fn redirected(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

fn read_file(path: &Path, limit: u64) -> KokoroResult<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)?;
    if redirected(&metadata) || !metadata.is_file() || metadata.len() == 0 || metadata.len() > limit
    {
        return Err(invalid("LangCore file is missing, linked or oversized"));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid("LangCore file is oversized"));
    }
    Ok(bytes)
}

fn find_rigs(
    directory: &Path,
    depth: usize,
    found: &mut Vec<PathBuf>,
    visited: &mut usize,
) -> KokoroResult<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        *visited += 1;
        if *visited > MAX_ARCHIVE_ENTRIES {
            return Err(invalid("Choose the folder of a single LangCore character"));
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if redirected(&metadata) {
            continue;
        }
        if metadata.is_dir() && depth < MAX_SEARCH_DEPTH {
            find_rigs(&path, depth + 1, found, visited)?;
        } else if metadata.is_file() && entry.file_name() == RIG_FILE {
            found.push(path);
        }
    }
    Ok(())
}

pub(crate) fn read_folder(root: &Path) -> KokoroResult<LangcorePack> {
    let metadata = fs::symlink_metadata(root)?;
    if redirected(&metadata) || !metadata.is_dir() {
        return Err(invalid("Choose a LangCore character folder"));
    }
    let mut rigs = Vec::new();
    find_rigs(root, 0, &mut rigs, &mut 0)?;
    let rig_path = match rigs.as_slice() {
        [only] => only.clone(),
        [] => return Err(invalid("No rig.json was found in this folder")),
        _ => return Err(invalid("Choose the folder of a single LangCore character")),
    };
    let base = rig_path
        .parent()
        .ok_or_else(|| invalid("Invalid LangCore folder"))?;
    let rig_bytes = read_file(&rig_path, MAX_JSON_BYTES)?;
    let (rig, files) = parse_rig(&rig_bytes)?;
    let parts_directory = base.join(PARTS_DIR);
    let parts_metadata = fs::symlink_metadata(&parts_directory)
        .map_err(|_| invalid("The parts/ folder is missing"))?;
    if redirected(&parts_metadata) || !parts_metadata.is_dir() {
        return Err(invalid("The parts/ folder is missing"));
    }
    let mut parts = BTreeMap::new();
    let mut total = 0_u64;
    for file in files {
        let data = read_file(&parts_directory.join(&file), MAX_PART_BYTES)?;
        total += data.len() as u64;
        if total > MAX_PACK_BYTES {
            return Err(invalid("LangCore pack is too large"));
        }
        parts.insert(file, data);
    }
    let mut meta = PackMeta::default();
    if let Ok(bytes) = read_file(&base.join(META_FILE), MAX_JSON_BYTES) {
        merge_meta(&mut meta, &bytes);
    }
    // The package manifest sits above the character folder, never above the chosen root.
    for ancestor in base.ancestors() {
        if let Ok(bytes) = read_file(&ancestor.join(MANIFEST_FILE), MAX_JSON_BYTES) {
            merge_meta(&mut meta, &bytes);
        }
        if ancestor == root {
            break;
        }
    }
    meta.notice = NOTICE_FILES
        .iter()
        .find_map(|name| notice_text(&read_file(&base.join(name), MAX_NOTICE_BYTES).ok()?));
    finish_pack(&rig_bytes, meta, parts, rig)
}

type Archive<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

fn open_archive(bytes: &[u8]) -> KokoroResult<Archive<'_>> {
    let archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| invalid("Unreadable zip file"))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(invalid("The zip holds too many files"));
    }
    Ok(archive)
}

fn rig_entries<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    names
        .filter(|name| name.rsplit('/').next() == Some(RIG_FILE) && !name.starts_with("__MACOSX/"))
        .map(ToOwned::to_owned)
        .collect()
}

/// A zip with a rig and no character manifest is treated as a LangCore pack.
pub(crate) fn looks_like_pack(bytes: &[u8]) -> bool {
    let Ok(archive) = open_archive(bytes) else {
        return false;
    };
    !rig_entries(archive.file_names()).is_empty()
        && !archive.file_names().any(|name| name == "character.json")
}

fn read_entry(archive: &mut Archive<'_>, name: &str, limit: u64) -> KokoroResult<Option<Vec<u8>>> {
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(_) => return Err(invalid("Unreadable zip entry")),
    };
    if entry.size() > limit {
        return Err(invalid("A file in the zip is oversized"));
    }
    let mut bytes = Vec::new();
    entry.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid("A file in the zip is oversized"));
    }
    Ok(Some(bytes))
}

pub(crate) fn read_zip(bytes: &[u8]) -> KokoroResult<LangcorePack> {
    let mut archive = open_archive(bytes)?;
    let rigs = rig_entries(archive.file_names());
    let rig_name = match rigs.as_slice() {
        [only] => only.clone(),
        [] => return Err(invalid("No rig.json was found in this zip")),
        _ => {
            return Err(invalid(
                "The zip holds several characters; import one character folder",
            ))
        }
    };
    let base = rig_name
        .strip_suffix(RIG_FILE)
        .unwrap_or_default()
        .to_owned();
    let rig_bytes = read_entry(&mut archive, &rig_name, MAX_JSON_BYTES)?
        .ok_or_else(|| invalid("Missing rig.json"))?;
    let (rig, files) = parse_rig(&rig_bytes)?;
    let mut parts = BTreeMap::new();
    let mut total = 0_u64;
    for file in files {
        // Entries are read by name into memory, so archive paths never reach disk.
        let data = read_entry(
            &mut archive,
            &format!("{base}{PARTS_DIR}/{file}"),
            MAX_PART_BYTES,
        )?
        .ok_or_else(|| invalid("A part image listed in rig.json is missing"))?;
        total += data.len() as u64;
        if total > MAX_PACK_BYTES {
            return Err(invalid("LangCore pack is too large"));
        }
        parts.insert(file, data);
    }
    let mut meta = PackMeta::default();
    if let Some(data) = read_entry(&mut archive, &format!("{base}{META_FILE}"), MAX_JSON_BYTES)? {
        merge_meta(&mut meta, &data);
    }
    let mut prefix = base.clone();
    loop {
        if let Some(data) = read_entry(
            &mut archive,
            &format!("{prefix}{MANIFEST_FILE}"),
            MAX_JSON_BYTES,
        )? {
            merge_meta(&mut meta, &data);
        }
        if prefix.is_empty() {
            break;
        }
        let trimmed = prefix.trim_end_matches('/');
        prefix = trimmed
            .rfind('/')
            .map(|index| trimmed[..=index].to_owned())
            .unwrap_or_default();
    }
    for name in NOTICE_FILES {
        if let Ok(Some(data)) = read_entry(&mut archive, &format!("{base}{name}"), MAX_NOTICE_BYTES)
        {
            meta.notice = notice_text(&data);
            break;
        }
    }
    finish_pack(&rig_bytes, meta, parts, rig)
}

/// Canonical zip used for staging a pack between preview and confirmation.
pub(crate) fn to_zip(pack: &LangcorePack) -> KokoroResult<Vec<u8>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // PNG data is already compressed.
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut add = |name: String, data: &[u8]| -> KokoroResult<()> {
        writer
            .start_file(name, options)
            .map_err(|error| KokoroError::Internal(error.to_string()))?;
        writer.write_all(data)?;
        Ok(())
    };
    add(RIG_FILE.into(), &serde_json::to_vec(&pack.rig)?)?;
    add(META_FILE.into(), &serde_json::to_vec(&pack.meta)?)?;
    if let Some(notice) = &pack.meta.notice {
        add(NOTICE_FILES[0].into(), notice.as_bytes())?;
    }
    for (file, data) in &pack.parts {
        add(format!("{PARTS_DIR}/{file}"), data)?;
    }
    let cursor = writer
        .finish()
        .map_err(|error| KokoroError::Internal(error.to_string()))?;
    Ok(cursor.into_inner())
}

fn content_id(pack: &LangcorePack) -> KokoroResult<String> {
    let mut hasher = Sha256::new();
    hasher.update(serde_json::to_vec(&pack.rig)?);
    for (file, data) in &pack.parts {
        hasher.update(file.as_bytes());
        hasher.update((data.len() as u64).to_le_bytes());
        hasher.update(data);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn library(app_data: &Path) -> PathBuf {
    app_data.join(LIBRARY_DIR)
}

fn model_directory(app_data: &Path, id: &str) -> KokoroResult<PathBuf> {
    if !is_valid_model_id(id) {
        return Err(invalid("Invalid LangCore model ID"));
    }
    let directory = library(app_data).join(id);
    let metadata =
        fs::symlink_metadata(&directory).map_err(|_| invalid("LangCore model was not found"))?;
    if redirected(&metadata) || !metadata.is_dir() {
        return Err(invalid("LangCore model was not found"));
    }
    Ok(directory)
}

fn read_info(directory: &Path, id: &str) -> KokoroResult<LangcoreModelInfo> {
    let info: LangcoreModelInfo =
        serde_json::from_slice(&read_file(&directory.join(INFO_FILE), MAX_JSON_BYTES)?)?;
    if info.id != id {
        return Err(invalid("Inconsistent LangCore model metadata"));
    }
    Ok(info)
}

pub(crate) fn install(app_data: &Path, pack: &LangcorePack) -> KokoroResult<LangcoreModelInfo> {
    let id = content_id(pack)?;
    let rig = pack
        .rig
        .as_object()
        .ok_or_else(|| invalid("LangCore rig must be a JSON object"))?;
    let info = LangcoreModelInfo {
        id: id.clone(),
        name: pack.meta.name.clone().unwrap_or_else(|| "LangCore".into()),
        author: pack.meta.author.clone(),
        license: pack.meta.license.clone(),
        part_count: rig
            .get("parts")
            .and_then(Value::as_array)
            .map_or(0, |parts| parts.len() as u32),
        canvas_width: dimension(rig, "canvasWidth")?,
        canvas_height: dimension(rig, "canvasHeight")?,
    };
    let root = library(app_data);
    fs::create_dir_all(&root)?;
    let _guard = LIBRARY_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let target = root.join(&id);
    if target.try_exists()? {
        return read_info(&model_directory(app_data, &id)?, &id);
    }
    let staging = tempfile::tempdir_in(&root)?;
    fs::create_dir(staging.path().join(PARTS_DIR))?;
    fs::write(
        staging.path().join(RIG_FILE),
        serde_json::to_vec(&pack.rig)?,
    )?;
    fs::write(staging.path().join(INFO_FILE), serde_json::to_vec(&info)?)?;
    if let Some(notice) = &pack.meta.notice {
        fs::write(staging.path().join(NOTICE_FILES[0]), notice)?;
    }
    for (file, data) in &pack.parts {
        fs::write(staging.path().join(PARTS_DIR).join(file), data)?;
    }
    fs::rename(staging.path(), target)?;
    Ok(info)
}

pub(crate) fn list_models(app_data: &Path) -> KokoroResult<Vec<LangcoreModelInfo>> {
    let root = library(app_data);
    if !root.try_exists()? {
        return Ok(Vec::new());
    }
    let mut models = Vec::new();
    for entry in fs::read_dir(root)? {
        let name = entry?.file_name();
        let Some(id) = name.to_str().filter(|id| is_valid_model_id(id)) else {
            continue;
        };
        match model_directory(app_data, id).and_then(|directory| read_info(&directory, id)) {
            Ok(info) => models.push(info),
            Err(error) => {
                tracing::warn!(target: "characters", %id, %error, "Skipping unavailable LangCore model")
            }
        }
    }
    models.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    Ok(models)
}

pub(crate) fn read_rig(app_data: &Path, id: &str) -> KokoroResult<LangcoreRig> {
    let directory = model_directory(app_data, id)?;
    let info = read_info(&directory, id)?;
    let rig_json = String::from_utf8(read_file(&directory.join(RIG_FILE), MAX_JSON_BYTES)?)
        .map_err(|_| invalid("LangCore rig is not UTF-8"))?;
    Ok(LangcoreRig { info, rig_json })
}

pub(crate) fn read_part(app_data: &Path, id: &str, file: &str) -> KokoroResult<Vec<u8>> {
    if !is_safe_part_name(file) {
        return Err(invalid("Invalid LangCore part name"));
    }
    read_file(
        &model_directory(app_data, id)?.join(PARTS_DIR).join(file),
        MAX_PART_BYTES,
    )
}

pub(crate) fn delete_model(app_data: &Path, id: &str) -> KokoroResult<()> {
    {
        let _guard = LIBRARY_WRITE
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let directory = model_directory(app_data, id)?;
        read_info(&directory, id)?;
        fs::remove_dir_all(directory)?;
    }
    update_selection(app_data, |bindings| bindings.retain(|_, model| model != id))
}

fn selection_path(app_data: &Path) -> PathBuf {
    app_data.join(SELECTION_DIR).join(SELECTION_FILE)
}

fn read_selection(app_data: &Path) -> Selection {
    read_file(&selection_path(app_data), MAX_JSON_BYTES)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn update_selection(
    app_data: &Path,
    change: impl FnOnce(&mut BTreeMap<String, String>),
) -> KokoroResult<()> {
    let _guard = LIBRARY_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut selection = read_selection(app_data);
    selection.version = 1;
    change(&mut selection.bindings);
    let path = selection_path(app_data);
    fs::create_dir_all(app_data.join(SELECTION_DIR))?;
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(&selection)?)?;
    fs::rename(&temporary, &path)?;
    Ok(())
}

/// The LangCore model shown for a character, if it is still installed.
pub(crate) fn binding(app_data: &Path, character_id: &str) -> Option<String> {
    let id = read_selection(app_data).bindings.remove(character_id)?;
    model_directory(app_data, &id).is_ok().then_some(id)
}

pub(crate) fn set_binding(
    app_data: &Path,
    character_id: &str,
    model_id: Option<&str>,
) -> KokoroResult<()> {
    if character_id.is_empty() || character_id.len() > 128 {
        return Err(invalid("Invalid character ID"));
    }
    if let Some(id) = model_id {
        model_directory(app_data, id)?;
    }
    update_selection(app_data, |bindings| match model_id {
        Some(id) => {
            bindings.insert(character_id.to_owned(), id.to_owned());
        }
        None => {
            bindings.remove(character_id);
        }
    })
}

#[cfg(test)]
pub(crate) mod tests;
