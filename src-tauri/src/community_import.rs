// pattern: Mixed (pure preview/hash helpers + staged filesystem/HTTP shell)
//! Community AI-companion import with mandatory attribution and license
//! confirmation. Nothing is written to the VRM library or character catalog
//! before the user explicitly accepts the previewed terms.
use crate::characters::catalog::CharacterCatalog;
use crate::characters::manifest::{
    is_valid_harness_matcher, CharacterAttribution, CharacterRuntimeProfile,
};
use crate::characters::merge::CharacterTemplateFields;
use crate::commands::registry::append_limited_chunk;
use crate::error::{KokoroError, KokoroResult};
use crate::langcore;
use crate::registry::client::{
    sha256_hex, verify_character_archive, MAX_CHARACTER_ARCHIVE_BYTES,
};
use crate::vrm::{self, VrmMetadata, MAX_MODEL_BYTES};
use chrono::Utc;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, State};
use uuid::Uuid;

pub const STAGING_DIR: &str = "community-import-staging";
pub const RECEIPTS_FILE: &str = "community-license-receipts.json";
pub const FORMAT_VRM: &str = "vrm";
pub const FORMAT_ZIP: &str = "zip";
pub const FORMAT_LANGCORE: &str = "langcore";

const MAX_COMMUNITY_DOWNLOAD_BYTES: u64 = MAX_CHARACTER_ARCHIVE_BYTES;
const MAX_PREVIEW_NAME_CHARS: usize = 128;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(180);

static RECEIPT_WRITE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, specta::Type)]
pub struct CommunityImportPreview {
    pub staged_token: String,
    pub format: String,
    pub name: String,
    pub author: String,
    pub license: String,
    pub license_url: Option<String>,
    /// License file shipped with the pack, shown verbatim before confirmation.
    pub license_text: Option<String>,
    pub other_license_url: Option<String>,
    pub commercial_usage: Option<String>,
    pub allow_redistribution: Option<bool>,
    pub commercial_note: Option<String>,
    pub redistribution_note: String,
    pub source: String,
    pub source_url: Option<String>,
    pub suggested_harness_matchers: Vec<String>,
    pub terms_sha256: String,
    pub terms_text: String,
}

#[derive(Clone, Debug, Deserialize, specta::Type)]
pub struct ConfirmCommunityImportRequest {
    pub staged_token: String,
    pub license_accepted: bool,
    #[serde(default)]
    pub character_name: Option<String>,
    #[serde(default)]
    pub harness_matchers: Option<Vec<String>>,
    #[serde(default)]
    pub activate: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, specta::Type)]
pub struct CommunityImportResult {
    pub character_id: String,
    pub name: String,
    pub format: String,
    pub vrm_model: Option<String>,
    pub attribution: CharacterAttribution,
    pub activated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, specta::Type)]
pub struct CommunityLicenseReceipt {
    pub character_id: String,
    pub source: String,
    pub source_url: Option<String>,
    pub format: String,
    pub author: String,
    pub license: String,
    pub commercial_note: Option<String>,
    pub accepted_at: i64,
    pub terms_sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct CommunityLicenseReceipts {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    receipts: Vec<CommunityLicenseReceipt>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StagedSource {
    source: String,
    #[serde(default)]
    source_url: Option<String>,
    format: String,
}

pub fn staging_directory(app_data: &Path) -> PathBuf {
    app_data.join(STAGING_DIR)
}

pub fn receipts_path(app_data: &Path) -> PathBuf {
    app_data.join(RECEIPTS_FILE)
}

fn validation(message: &str) -> KokoroError {
    KokoroError::Validation(message.to_owned())
}

fn is_safe_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 64
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn limit_for_format(format: &str) -> u64 {
    if format == FORMAT_VRM {
        MAX_MODEL_BYTES
    } else {
        MAX_COMMUNITY_DOWNLOAD_BYTES
    }
}

fn detect_format(bytes: &[u8]) -> KokoroResult<&'static str> {
    if bytes.starts_with(b"glTF") {
        Ok(FORMAT_VRM)
    } else if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        Ok(FORMAT_ZIP)
    } else {
        Err(validation(
            "unsupported community import file: expected a .vrm model or character .zip",
        ))
    }
}

fn redirected(metadata: &fs::Metadata) -> bool {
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

fn read_local_candidate(path: &Path) -> KokoroResult<(Vec<u8>, &'static str)> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() {
        // A LangCore character folder is repacked so staging holds a single file.
        let pack = langcore::read_folder(path)?;
        return Ok((langcore::to_zip(&pack)?, FORMAT_LANGCORE));
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);
    let expected = match extension.as_deref() {
        Some("vrm") => FORMAT_VRM,
        Some("zip") => FORMAT_ZIP,
        _ => {
            return Err(validation(
                "choose a .vrm model, a character .zip or a LangCore folder",
            ))
        }
    };
    if redirected(&metadata) || !metadata.is_file() {
        return Err(validation("community import source must be a regular file"));
    }
    let limit = limit_for_format(expected);
    if metadata.len() == 0 || metadata.len() > limit {
        return Err(validation(
            "community import file is empty or exceeds the size limit",
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(validation(
            "community import file exceeds the size limit",
        ));
    }
    let detected = detect_format(&bytes)?;
    if detected != expected {
        return Err(validation(
            "community import file contents do not match its extension",
        ));
    }
    normalize_candidate(bytes, detected)
}

/// Zips that hold a LangCore rig are reduced to the files PawChan reads.
fn normalize_candidate(
    bytes: Vec<u8>,
    format: &'static str,
) -> KokoroResult<(Vec<u8>, &'static str)> {
    if format == FORMAT_ZIP && langcore::looks_like_pack(&bytes) {
        let pack = langcore::read_zip(&bytes)?;
        return Ok((langcore::to_zip(&pack)?, FORMAT_LANGCORE));
    }
    Ok((bytes, format))
}

/// GitHub release downloads may follow a single HTTPS hop to GitHub's signed
/// asset hosts. Every other redirect is rejected.
pub fn community_redirect_allowed(previous: &[reqwest::Url], next: &reqwest::Url) -> bool {
    let [source] = previous else {
        return false;
    };
    let source_host = source.host_str().unwrap_or_default();
    let source_allowed = matches!(
        source_host,
        "github.com"
            | "raw.githubusercontent.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
    );
    source_allowed
        && next.scheme() == "https"
        && next.username().is_empty()
        && next.password().is_none()
        && next.port().is_none()
        && next.fragment().is_none()
        && matches!(
            next.host_str(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        )
}

fn community_http_client() -> KokoroResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .referer(false)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if community_redirect_allowed(attempt.previous(), attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|error| {
            KokoroError::ExternalService(format!(
                "failed to configure community download client: {error}"
            ))
        })
}

async fn fetch_remote_candidate(url: &str) -> KokoroResult<Vec<u8>> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|error| validation(&format!("invalid community import URL: {error}")))?;
    if parsed.scheme() != "https" || parsed.username() != "" || parsed.password().is_some() {
        return Err(validation(
            "community import links must use HTTPS without credentials",
        ));
    }
    let response = community_http_client()?
        .get(parsed)
        .send()
        .await
        .map_err(|error| {
            let reason = if error.is_timeout() { "timeout" } else { "network error" };
            KokoroError::ExternalService(format!(
                "community download: {reason}: {}",
                error.without_url()
            ))
        })?;
    if !response.status().is_success() {
        return Err(KokoroError::ExternalService(format!(
            "community download returned unexpected HTTP status {}",
            response.status()
        )));
    }
    if response
        .content_length()
        .is_some_and(|size| size > MAX_COMMUNITY_DOWNLOAD_BYTES)
    {
        return Err(validation(
            "community download exceeds the permitted size limit",
        ));
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| KokoroError::ExternalService(format!(
            "community download: {}",
            error.without_url()
        )))?;
        append_limited_chunk(&mut bytes, &chunk, MAX_COMMUNITY_DOWNLOAD_BYTES)
            .map_err(|_| validation("community download exceeds the permitted size limit"))?;
    }
    Ok(bytes)
}

fn truncate_name(name: &str) -> String {
    name.trim().chars().take(MAX_PREVIEW_NAME_CHARS).collect()
}

fn restriction_note(
    license: &str,
    commercial_usage: Option<&str>,
    allow_redistribution: Option<bool>,
) -> Option<String> {
    let lowered = license.to_ascii_lowercase();
    let mut notes = Vec::new();
    if lowered.contains("-nc")
        || lowered.contains("by-nc")
        || lowered.contains("noncommercial")
        || lowered.contains("non-commercial")
    {
        notes.push("The license marks this work as non-commercial (NC).".to_string());
    }
    if lowered.contains("-nd")
        || lowered.contains("no derivative")
        || lowered.contains("noderivatives")
    {
        notes.push("The license restricts derivative works (ND).".to_string());
    }
    if allow_redistribution == Some(false) {
        notes.push("The model metadata does not allow redistribution.".to_string());
    }
    if let Some(usage) = commercial_usage {
        let lower = usage.to_ascii_lowercase();
        if lower.contains("disallow")
            || lower.contains("nonprofit")
            || lower.contains("non-profit")
            || lower.contains("personal")
            || lower.contains("non-commercial")
        {
            notes.push(format!("VRM metadata commercial usage: {usage}."));
        }
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

fn redistribution_note(restriction: Option<&str>) -> String {
    match restriction {
        Some(note) => note.to_string(),
        None => "Keep the original author's license; do not redistribute files unless the license allows it."
            .to_string(),
    }
}

fn suggested_matchers_from_name(name: &str) -> Vec<String> {
    const GENERIC: &[&str] = &["avatar", "model", "vrm", "sample", "character", "girl", "boy"];
    let token = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .find(|part| part.len() >= 3)
        .map(str::to_ascii_lowercase);
    match token {
        Some(token) if !GENERIC.contains(&token.as_str()) => {
            let pattern = format!("{token}*");
            if is_valid_harness_matcher(&pattern) {
                vec![pattern]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn terms_summary(
    format: &str,
    name: &str,
    author: &str,
    license: &str,
    license_url: Option<&str>,
    other_license_url: Option<&str>,
    commercial_usage: Option<&str>,
    allow_redistribution: Option<bool>,
    source_url: Option<&str>,
    note: &str,
) -> String {
    let mut lines = vec![
        "PawChan community import terms v1".to_string(),
        format!("format: {format}"),
        format!("name: {name}"),
        format!("author: {author}"),
        format!("license: {license}"),
    ];
    if let Some(url) = license_url {
        lines.push(format!("license_url: {url}"));
    }
    if let Some(url) = other_license_url {
        lines.push(format!("other_license_url: {url}"));
    }
    if let Some(usage) = commercial_usage {
        lines.push(format!("commercial_usage: {usage}"));
    }
    if let Some(allow) = allow_redistribution {
        lines.push(format!("allow_redistribution: {allow}"));
    }
    if let Some(url) = source_url {
        lines.push(format!("source_url: {url}"));
    }
    lines.push(format!("notice: {note}"));
    lines.join("\n")
}

struct PreviewFields {
    name: String,
    author: String,
    license: String,
    license_url: Option<String>,
    other_license_url: Option<String>,
    commercial_usage: Option<String>,
    allow_redistribution: Option<bool>,
    restriction: Option<String>,
    suggested: Vec<String>,
    license_text: Option<String>,
}

fn vrm_preview_fields(metadata: &VrmMetadata, fallback_stem: Option<&str>) -> PreviewFields {
    let name = metadata
        .name
        .as_deref()
        .map(truncate_name)
        .filter(|value| !value.is_empty())
        .or_else(|| fallback_stem.map(truncate_name).filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "VRM Character".to_string());
    let author = if metadata.authors.is_empty() {
        "Unknown author".to_string()
    } else {
        metadata.authors.join(", ")
    };
    let license = metadata
        .license_name
        .clone()
        .or_else(|| metadata.license_url.clone())
        .unwrap_or_else(|| "VRM license (see model metadata)".to_string());
    let restriction = restriction_note(
        &license,
        metadata.commercial_usage.as_deref(),
        metadata.allow_redistribution,
    );
    let suggested = suggested_matchers_from_name(&name);
    PreviewFields {
        name,
        author,
        license,
        license_url: metadata.license_url.clone(),
        other_license_url: metadata.other_license_url.clone(),
        commercial_usage: metadata.commercial_usage.clone(),
        allow_redistribution: metadata.allow_redistribution,
        restriction,
        suggested,
        license_text: None,
    }
}

fn langcore_preview_fields(
    pack: &langcore::LangcorePack,
    fallback_stem: Option<&str>,
) -> PreviewFields {
    let name = pack
        .meta
        .name
        .as_deref()
        .or(fallback_stem)
        .map(truncate_name)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "LangCore Character".to_string());
    // Terms written in prose are shown in full instead of being guessed at.
    let notice = pack.meta.notice.clone();
    let fallback = |unknown: &str| match notice {
        Some(_) => "See the pack's license file".to_string(),
        None => unknown.to_string(),
    };
    let author = pack
        .meta
        .author
        .clone()
        .unwrap_or_else(|| fallback("Unknown author"));
    let license = pack
        .meta
        .license
        .clone()
        .unwrap_or_else(|| fallback("Unknown license (check the source)"));
    let restriction = restriction_note(&license, None, None);
    let suggested = suggested_matchers_from_name(&name);
    PreviewFields {
        name,
        author,
        license,
        license_url: None,
        other_license_url: None,
        commercial_usage: None,
        allow_redistribution: None,
        restriction,
        suggested,
        license_text: notice,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_preview(
    token: String,
    source: &str,
    source_url: Option<&str>,
    format: &str,
    bytes: &[u8],
    fallback_stem: Option<&str>,
) -> KokoroResult<CommunityImportPreview> {
    let detected = detect_format(bytes)?;
    let expected_container = if format == FORMAT_LANGCORE {
        FORMAT_ZIP
    } else {
        format
    };
    if detected != expected_container {
        return Err(validation("community import format does not match its contents"));
    }
    let fields = if format == FORMAT_LANGCORE {
        langcore_preview_fields(&langcore::read_zip(bytes)?, fallback_stem)
    } else if format == FORMAT_VRM {
        let metadata = vrm::inspect_metadata(bytes)?;
        vrm_preview_fields(&metadata, fallback_stem)
    } else {
        let verified = verify_character_archive(bytes, None, &crate::commands::registry::engine_version())
            .map_err(|error| validation(&error.to_string()))?;
        let manifest = &verified.manifest;
        let name = truncate_name(&manifest.name);
        let license = manifest.license.clone();
        let restriction = restriction_note(&license, None, None);
        let suggested = if manifest.harness_matchers.is_empty() {
            suggested_matchers_from_name(&name)
        } else {
            manifest.harness_matchers.clone()
        };
        PreviewFields {
            name,
            author: manifest.author.clone(),
            license,
            license_url: None,
            other_license_url: None,
            commercial_usage: None,
            allow_redistribution: None,
            restriction,
            suggested,
            license_text: None,
        }
    };
    let note = redistribution_note(fields.restriction.as_deref());
    let mut terms_text = terms_summary(
        format,
        &fields.name,
        &fields.author,
        &fields.license,
        fields.license_url.as_deref(),
        fields.other_license_url.as_deref(),
        fields.commercial_usage.as_deref(),
        fields.allow_redistribution,
        source_url,
        &note,
    );
    if let Some(text) = &fields.license_text {
        terms_text.push_str(&format!(
            "\nlicense_file_sha256: {}",
            sha256_hex(text.as_bytes())
        ));
    }
    let terms_sha256 = sha256_hex(terms_text.as_bytes());
    Ok(CommunityImportPreview {
        staged_token: token,
        format: format.to_string(),
        name: fields.name,
        author: fields.author,
        license: fields.license,
        license_url: fields.license_url,
        license_text: fields.license_text,
        other_license_url: fields.other_license_url,
        commercial_usage: fields.commercial_usage,
        allow_redistribution: fields.allow_redistribution,
        commercial_note: fields.restriction,
        redistribution_note: note,
        source: source.to_string(),
        source_url: source_url.map(ToOwned::to_owned),
        suggested_harness_matchers: fields.suggested,
        terms_sha256,
        terms_text,
    })
}

fn stage_bytes(
    app_data: &Path,
    source: &str,
    source_url: Option<&str>,
    bytes: &[u8],
    format: &str,
    fallback_stem: Option<&str>,
) -> KokoroResult<CommunityImportPreview> {
    let token = Uuid::new_v4().to_string();
    let preview = build_preview(
        token.clone(),
        source,
        source_url,
        format,
        bytes,
        fallback_stem,
    )?;
    let directory = staging_directory(app_data);
    fs::create_dir_all(&directory)?;
    let data_path = directory.join(format!("{token}.{format}"));
    let mut output = fs::File::create(&data_path)?;
    use std::io::Write;
    output.write_all(bytes)?;
    output.sync_all()?;
    let sidecar = StagedSource {
        source: source.to_string(),
        source_url: source_url.map(ToOwned::to_owned),
        format: format.to_string(),
    };
    let sidecar_path = directory.join(format!("{token}.json"));
    fs::write(&sidecar_path, serde_json::to_vec(&sidecar)?)?;
    Ok(preview)
}

pub(crate) fn preview_local_source(
    app_data: &Path,
    source: &str,
) -> KokoroResult<CommunityImportPreview> {
    let path = Path::new(source);
    let (bytes, format) = read_local_candidate(path)?;
    if format == FORMAT_VRM {
        // Read-only metadata preview; the library is not touched until confirm.
        let _metadata = vrm::inspect_file(path)?;
    }
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .map(ToOwned::to_owned);
    stage_bytes(app_data, source, None, &bytes, format, stem.as_deref())
}

fn is_url_source(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

fn staged_data_path(app_data: &Path, token: &str, format: &str) -> KokoroResult<PathBuf> {
    if !is_safe_token(token) {
        return Err(validation("invalid staged import token"));
    }
    let format = match format {
        FORMAT_VRM => FORMAT_VRM,
        FORMAT_ZIP => FORMAT_ZIP,
        FORMAT_LANGCORE => FORMAT_LANGCORE,
        _ => return Err(validation("invalid staged import format")),
    };
    Ok(staging_directory(app_data).join(format!("{token}.{format}")))
}

fn read_staged(app_data: &Path, token: &str) -> KokoroResult<(StagedSource, Vec<u8>)> {
    if !is_safe_token(token) {
        return Err(validation("invalid staged import token"));
    }
    let directory = staging_directory(app_data);
    let sidecar_path = directory.join(format!("{token}.json"));
    let sidecar_metadata = fs::symlink_metadata(&sidecar_path)
        .map_err(|_| validation("staged community import was not found or expired"))?;
    if redirected(&sidecar_metadata) || !sidecar_metadata.is_file() || sidecar_metadata.len() > 4096 {
        return Err(validation("invalid staged community import metadata"));
    }
    let sidecar: StagedSource = serde_json::from_slice(&fs::read(&sidecar_path)?)
        .map_err(|_| validation("invalid staged community import metadata"))?;
    let data_path = staged_data_path(app_data, token, &sidecar.format)?;
    let metadata = fs::symlink_metadata(&data_path)
        .map_err(|_| validation("staged community import was not found or expired"))?;
    if redirected(&metadata) || !metadata.is_file() {
        return Err(validation("invalid staged community import file"));
    }
    let limit = limit_for_format(&sidecar.format);
    if metadata.len() == 0 || metadata.len() > limit {
        return Err(validation("staged community import file is invalid or oversized"));
    }
    let bytes = fs::read(&data_path)?;
    Ok((sidecar, bytes))
}

fn remove_staged_files(app_data: &Path, token: &str) {
    for extension in [FORMAT_VRM, FORMAT_ZIP, FORMAT_LANGCORE, "json"] {
        let _ = fs::remove_file(staging_directory(app_data).join(format!("{token}.{extension}")));
    }
}

/// Drops previews that were neither confirmed nor cancelled before the last exit.
pub fn clear_abandoned_staging(app_data: &Path) {
    match fs::remove_dir_all(staging_directory(app_data)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!(target: "characters", "failed to clear community import staging: {error}");
        }
        _ => {}
    }
}

fn append_receipt(app_data: &Path, receipt: CommunityLicenseReceipt) -> KokoroResult<()> {
    let _guard = RECEIPT_WRITE.lock().unwrap_or_else(|error| error.into_inner());
    let path = receipts_path(app_data);
    let mut store = if path.try_exists()? {
        let raw = fs::read(&path)?;
        serde_json::from_slice::<CommunityLicenseReceipts>(&raw)
            .map_err(|_| validation("community license receipt log is corrupted"))?
    } else {
        CommunityLicenseReceipts::default()
    };
    store.version = 1;
    store.receipts.push(receipt);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = app_data.join(format!(".community-receipts-{}.tmp", Uuid::new_v4()));
    fs::write(&temporary, serde_json::to_vec_pretty(&store)?)?;
    if let Err(error) = fs::rename(&temporary, &path) {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}

fn normalize_matchers(matchers: Vec<String>) -> KokoroResult<Vec<String>> {
    let mut normalized = Vec::new();
    for matcher in matchers {
        if !is_valid_harness_matcher(&matcher) {
            return Err(validation("invalid harness matcher pattern"));
        }
        if !normalized.contains(&matcher) {
            normalized.push(matcher);
        }
    }
    Ok(normalized)
}

async fn activate_if_requested(
    activate: bool,
    app_data: &Path,
    character_id: &str,
    activation: Option<(&crate::characters::activation::ActivationCoordinator, &crate::ai::context::AIOrchestrator)>,
) -> KokoroResult<bool> {
    if !activate {
        return Ok(false);
    }
    let Some((coordinator, orchestrator)) = activation else {
        return Err(KokoroError::Internal(
            "character activation is unavailable for this import".to_string(),
        ));
    };
    crate::commands::characters::activate_character_for_harness(
        coordinator,
        orchestrator,
        app_data,
        character_id,
    )
    .await?;
    Ok(true)
}

pub(crate) async fn confirm_import_in_pool(
    pool: &SqlitePool,
    app_data: &Path,
    request: ConfirmCommunityImportRequest,
    activation: Option<(
        &crate::characters::activation::ActivationCoordinator,
        &crate::ai::context::AIOrchestrator,
    )>,
) -> KokoroResult<CommunityImportResult> {
    if !request.license_accepted {
        return Err(validation(
            "you must accept the author credit and license terms before importing",
        ));
    }
    let (staged, bytes) = read_staged(app_data, &request.staged_token)?;
    let preview = build_preview(
        request.staged_token.clone(),
        &staged.source,
        staged.source_url.as_deref(),
        &staged.format,
        &bytes,
        None,
    )?;
    let display_name = request
        .character_name
        .as_deref()
        .map(truncate_name)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| preview.name.clone());
    let matchers = match request.harness_matchers {
        Some(matchers) => normalize_matchers(matchers)?,
        None => preview.suggested_harness_matchers.clone(),
    };
    let now = Utc::now().timestamp_millis();
    let attribution = CharacterAttribution {
        author: preview.author.clone(),
        license: preview.license.clone(),
        source_url: preview.source_url.clone(),
        commercial_note: preview.commercial_note.clone(),
        accepted_at: now,
        terms_sha256: preview.terms_sha256.clone(),
    };
    let character_id = format!("community-{}", Uuid::new_v4());
    let mut langcore_model = None;
    let (vrm_model, runtime_profile, zip_manifest) = if staged.format == FORMAT_LANGCORE {
        let model = langcore::install(app_data, &langcore::read_zip(&bytes)?)?;
        langcore_model = Some(model.id);
        let profile = CharacterRuntimeProfile {
            harness_matchers: matchers.clone(),
            attribution: Some(attribution.clone()),
            ..Default::default()
        };
        (None, profile, None)
    } else if staged.format == FORMAT_VRM {
        let data_path = staged_data_path(app_data, &request.staged_token, &staged.format)?;
        let model = vrm::import_model(app_data, &data_path)?;
        let profile = CharacterRuntimeProfile {
            vrm_model: Some(model.id.clone()),
            harness_matchers: matchers.clone(),
            attribution: Some(attribution.clone()),
            ..Default::default()
        };
        (Some(model.id), profile, None)
    } else {
        let verified =
            verify_character_archive(&bytes, None, &crate::commands::registry::engine_version())
                .map_err(|error| validation(&error.to_string()))?;
        crate::commands::registry::check_package_model_policy(&verified)?;
        let catalog = CharacterCatalog::new(
            app_data.join("characters"),
            crate::commands::registry::engine_version(),
        );
        let entry = catalog
            .install_zip(Cursor::new(verified.bytes))
            .map_err(|error| validation(&format!("failed to install character package: {error}")))?;
        let manifest = entry.manifest.clone();
        let mut profile = CharacterTemplateFields::from(&manifest)
            .runtime
            .unwrap_or_default();
        if !matchers.is_empty() {
            profile.harness_matchers = matchers.clone();
        }
        profile.attribution = Some(attribution.clone());
        (None, profile, Some(manifest))
    };
    let runtime_profile_json = serde_json::to_string(&runtime_profile).map_err(|error| {
        KokoroError::Internal(format!("failed to serialize runtime profile: {error}"))
    })?;
    let (source_format, template_id, template_version, snapshot, persona, greeting, description, avatar) =
        if let Some(manifest) = zip_manifest {
            let snapshot = serde_json::to_string(&manifest).map_err(|error| {
                KokoroError::Internal(format!("failed to serialize manifest: {error}"))
            })?;
            (
                "template".to_string(),
                Some(manifest.id),
                Some(manifest.version),
                Some(snapshot),
                manifest.persona,
                manifest.greeting,
                manifest.description,
                manifest.avatar,
            )
        } else {
            (
                "manual".to_string(),
                None,
                None,
                None,
                format!(
                    "You are {display_name}, a community-imported AI companion. Stay in character and respond warmly and concisely."
                ),
                format!("Hi, I'm {display_name}."),
                format!(
                    "Community AI companion imported with author credit: {}",
                    preview.author
                ),
                None,
            )
        };
    let create = crate::commands::characters::CreateCharacterRequest {
        id: character_id.clone(),
        name: display_name.clone(),
        persona,
        user_nickname: "User".to_string(),
        source_format,
        created_at: now,
        updated_at: now,
        template_id,
        template_version,
        template_snapshot_json: snapshot,
        description,
        avatar_path: avatar,
        greeting,
        example_dialogue: String::new(),
        runtime_profile_json,
        user_modified_at: None,
    };
    crate::commands::characters::create_character_in_pool(pool, create).await?;
    // Bound before activation so the desktop pet shows the new model at once.
    if let Some(model_id) = &langcore_model {
        langcore::set_binding(app_data, &character_id, Some(model_id))?;
    }
    append_receipt(
        app_data,
        CommunityLicenseReceipt {
            character_id: character_id.clone(),
            source: preview.source.clone(),
            source_url: preview.source_url.clone(),
            format: staged.format.clone(),
            author: preview.author.clone(),
            license: preview.license.clone(),
            commercial_note: preview.commercial_note.clone(),
            accepted_at: now,
            terms_sha256: preview.terms_sha256.clone(),
        },
    )?;
    let activated = activate_if_requested(
        request.activate.unwrap_or(false),
        app_data,
        &character_id,
        activation,
    )
    .await?;
    remove_staged_files(app_data, &request.staged_token);
    Ok(CommunityImportResult {
        character_id,
        name: display_name,
        format: staged.format,
        vrm_model,
        attribution,
        activated,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn preview_community_import(
    app: AppHandle,
    source: String,
) -> Result<CommunityImportPreview, KokoroError> {
    let _work = crate::ipc::admit_operation(&app, "community-import", "preview")?;
    let app_data = crate::utils::paths::try_app_data_dir()?;
    let source = source.trim().to_string();
    if source.is_empty() {
        return Err(validation("community import source cannot be empty"));
    }
    if is_url_source(&source) {
        let bytes = fetch_remote_candidate(&source).await?;
        let format = detect_format(&bytes)?;
        if bytes.len() as u64 > limit_for_format(format) {
            return Err(validation("community download exceeds the permitted size limit"));
        }
        let (bytes, format) = normalize_candidate(bytes, format)?;
        tokio::task::spawn_blocking(move || {
            let _work = _work;
            stage_bytes(&app_data, &source, Some(&source), &bytes, format, None)
        })
        .await
        .map_err(|error| KokoroError::Internal(error.to_string()))?
    } else {
        tokio::task::spawn_blocking(move || {
            let _work = _work;
            preview_local_source(&app_data, &source)
        })
        .await
        .map_err(|error| KokoroError::Internal(error.to_string()))?
    }
}

#[tauri::command]
#[specta::specta]
pub async fn confirm_community_import(
    app: AppHandle,
    request: ConfirmCommunityImportRequest,
    orchestrator: State<'_, crate::ai::context::AIOrchestrator>,
    coordinator: State<'_, crate::characters::activation::ActivationCoordinator>,
) -> Result<CommunityImportResult, KokoroError> {
    let _work = crate::ipc::admit_operation(&app, "community-import", "confirm")?;
    let app_data = crate::utils::paths::try_app_data_dir()?;
    confirm_import_in_pool(
        &orchestrator.db,
        &app_data,
        request,
        Some((&coordinator, &orchestrator)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_community_import(
    app: AppHandle,
    staged_token: String,
) -> Result<(), KokoroError> {
    let _work = crate::ipc::admit_operation(&app, "community-import", "cancel")?;
    if !is_safe_token(&staged_token) {
        return Err(validation("invalid staged import token"));
    }
    let app_data = crate::utils::paths::try_app_data_dir()?;
    tokio::task::spawn_blocking(move || {
        let _work = _work;
        remove_staged_files(&app_data, &staged_token);
        Ok(())
    })
    .await
    .map_err(|error| KokoroError::Internal(error.to_string()))?
}

#[cfg(test)]
#[path = "community_import_tests.rs"]
mod tests;
