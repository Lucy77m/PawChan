use super::*;
use serde_json::{json, Value};
use sqlx::sqlite::SqlitePoolOptions;
use std::io::Write;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

fn vrm_document(legacy: bool) -> Value {
    let names = [
        "hips",
        "spine",
        "head",
        "leftUpperLeg",
        "leftLowerLeg",
        "leftFoot",
        "rightUpperLeg",
        "rightLowerLeg",
        "rightFoot",
        "leftUpperArm",
        "leftLowerArm",
        "leftHand",
        "rightUpperArm",
        "rightLowerArm",
        "rightHand",
    ];
    let mut doc = json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "byteLength": 4 }],
        "bufferViews": [{ "buffer": 0, "byteLength": 4 }],
        "nodes": (0..15).map(|_| json!({})).collect::<Vec<_>>(),
        "meshes": [{}],
        "scenes": [{}],
    });
    if legacy {
        let bones = names
            .iter()
            .enumerate()
            .map(|(index, name)| json!({"bone": name, "node": index}))
            .collect::<Vec<_>>();
        doc["extensions"] = json!({"VRM": {
            "specVersion": "0.0",
            "meta": {
                "title": "DeepSeek-Fish",
                "version": "0.2",
                "author": "Original Artist",
                "licenseName": "CC BY-NC-SA 4.0",
                "otherLicenseUrl": "https://example.test/license",
                "commercialUssageName": "Disallow"
            },
            "humanoid": {"humanBones": bones}
        }});
    } else {
        let bones = names
            .iter()
            .enumerate()
            .map(|(index, name)| (name.to_string(), json!({"node": index})))
            .collect::<serde_json::Map<_, _>>();
        doc["extensionsUsed"] = json!(["VRMC_vrm"]);
        doc["extensions"] = json!({"VRMC_vrm": {
            "specVersion": "1.0",
            "meta": {
                "name": "DeepSeek-Fish",
                "version": "1.0",
                "authors": ["Original Artist", "Co Artist"],
                "licenseUrl": "https://vrm.dev/licenses/1.0/",
                "otherLicenseUrl": "https://example.test/extra",
                "commercialUsage": "personalNonProfit",
                "allowRedistribution": false
            },
            "humanoid": {"humanBones": bones}
        }});
    }
    doc
}

fn glb(doc: Value) -> Vec<u8> {
    let mut json = serde_json::to_vec(&doc).unwrap();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut bytes = b"glTF".to_vec();
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&(32 + json.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(json.len() as u32).to_le_bytes());
    bytes.extend_from_slice(b"JSON");
    bytes.extend_from_slice(&json);
    bytes.extend_from_slice(&4u32.to_le_bytes());
    bytes.extend_from_slice(b"BIN\0abcd");
    bytes
}

fn zip_fixture() -> Vec<u8> {
    let manifest = json!({
        "schema_version": 1,
        "engine_version": ">=0.5.0, <0.6.0",
        "id": "community-role",
        "version": "1.0.0",
        "name": "Claude-Sister",
        "description": "Community companion",
        "author": "Zip Artist",
        "license": "CC BY-NC-SA 4.0",
        "persona": "Be warm.",
        "greeting": "Hello"
    });
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default();
        writer.start_file("character.json", options).unwrap();
        writer
            .write_all(serde_json::to_string(&manifest).unwrap().as_bytes())
            .unwrap();
        writer.start_file("LICENSE", options).unwrap();
        writer.write_all(b"CC BY-NC-SA 4.0 by Zip Artist").unwrap();
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

async fn migrated_pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    pool
}

#[test]
fn vrm_metadata_extracts_both_spec_generations() {
    let legacy = vrm::inspect_metadata(&glb(vrm_document(true))).unwrap();
    assert_eq!(legacy.spec_version, "0.0");
    assert_eq!(legacy.name.as_deref(), Some("DeepSeek-Fish"));
    assert_eq!(legacy.version.as_deref(), Some("0.2"));
    assert_eq!(legacy.authors, vec!["Original Artist"]);
    assert_eq!(legacy.license_name.as_deref(), Some("CC BY-NC-SA 4.0"));
    assert_eq!(
        legacy.other_license_url.as_deref(),
        Some("https://example.test/license")
    );
    assert_eq!(legacy.commercial_usage.as_deref(), Some("Disallow"));
    assert_eq!(legacy.allow_redistribution, None);

    let modern = vrm::inspect_metadata(&glb(vrm_document(false))).unwrap();
    assert_eq!(modern.spec_version, "1.0");
    assert_eq!(modern.authors, vec!["Original Artist", "Co Artist"]);
    assert_eq!(
        modern.license_url.as_deref(),
        Some("https://vrm.dev/licenses/1.0/")
    );
    assert_eq!(modern.commercial_usage.as_deref(), Some("personalNonProfit"));
    assert_eq!(modern.allow_redistribution, Some(false));
}

#[test]
fn preview_local_vrm_stages_without_touching_the_library() {
    let temp = TempDir::new().unwrap();
    let app = temp.path();
    let source = app.join("DeepSeek-Fish.vrm");
    fs::write(&source, glb(vrm_document(false))).unwrap();
    let preview = preview_local_source(app, source.to_str().unwrap()).unwrap();
    assert_eq!(preview.format, FORMAT_VRM);
    assert_eq!(preview.name, "DeepSeek-Fish");
    assert_eq!(preview.author, "Original Artist, Co Artist");
    assert_eq!(preview.license, "https://vrm.dev/licenses/1.0/");
    assert!(preview.terms_sha256.len() == 64);
    assert!(preview.redistribution_note.contains("redistribution"));
    assert_eq!(preview.suggested_harness_matchers, vec!["deepseek*"]);
    assert!(!app.join("vrm_models").exists());
    assert!(staging_directory(app)
        .join(format!("{}.vrm", preview.staged_token))
        .is_file());
}

#[test]
fn preview_rejects_bad_extensions_and_redirects() {
    let temp = TempDir::new().unwrap();
    let app = temp.path();
    let wrong = app.join("model.txt");
    fs::write(&wrong, glb(vrm_document(false))).unwrap();
    assert!(preview_local_source(app, wrong.to_str().unwrap()).is_err());

    let from_github =
        reqwest::Url::parse("https://github.com/a/b/releases/download/v1/model.vrm").unwrap();
    let asset =
        reqwest::Url::parse("https://release-assets.githubusercontent.com/x/model.vrm").unwrap();
    assert!(community_redirect_allowed(
        std::slice::from_ref(&from_github),
        &asset
    ));
    let objects =
        reqwest::Url::parse("https://objects.githubusercontent.com/x/model.zip").unwrap();
    assert!(community_redirect_allowed(
        std::slice::from_ref(&from_github),
        &objects
    ));
    assert!(!community_redirect_allowed(
        &[from_github.clone(), asset.clone()],
        &objects
    ));
    assert!(!community_redirect_allowed(
        &[from_github.clone()],
        &reqwest::Url::parse("https://evil.test/model.vrm").unwrap()
    ));
    assert!(!community_redirect_allowed(
        &[reqwest::Url::parse("https://example.test/a.vrm").unwrap()],
        &asset
    ));
    assert!(!community_redirect_allowed(
        &[from_github],
        &reqwest::Url::parse("http://release-assets.githubusercontent.com/x").unwrap()
    ));
}

#[tokio::test]
async fn confirm_requires_acceptance_and_creates_vrm_character_with_receipt() {
    let temp = TempDir::new().unwrap();
    let app = temp.path().join("app");
    let pool = migrated_pool().await;
    let source = temp.path().join("DeepSeek-Fish.vrm");
    fs::write(&source, glb(vrm_document(true))).unwrap();
    let preview = preview_local_source(&app, source.to_str().unwrap()).unwrap();

    let rejected = confirm_import_in_pool(
        &pool,
        &app,
        ConfirmCommunityImportRequest {
            staged_token: preview.staged_token.clone(),
            license_accepted: false,
            character_name: None,
            harness_matchers: None,
            activate: None,
        },
        None,
    )
    .await;
    assert!(rejected.is_err());
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM characters")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    assert!(!app.join("vrm_models").exists());

    let result = confirm_import_in_pool(
        &pool,
        &app,
        ConfirmCommunityImportRequest {
            staged_token: preview.staged_token.clone(),
            license_accepted: true,
            character_name: Some("My Fish".to_string()),
            harness_matchers: Some(vec![
                "deepseek*".to_string(),
                "harness:dsh".to_string(),
            ]),
            activate: None,
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(result.name, "My Fish");
    assert_eq!(result.format, FORMAT_VRM);
    assert!(result.vrm_model.is_some());
    assert!(!result.activated);
    assert_eq!(result.attribution.author, "Original Artist");
    assert_eq!(result.attribution.terms_sha256, preview.terms_sha256);

    let profile_json: String =
        sqlx::query_scalar("SELECT runtime_profile_json FROM characters WHERE id = ?")
            .bind(&result.character_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let profile: CharacterRuntimeProfile = serde_json::from_str(&profile_json).unwrap();
    assert_eq!(profile.vrm_model.as_deref(), result.vrm_model.as_deref());
    assert_eq!(
        profile.harness_matchers,
        vec!["deepseek*", "harness:dsh"]
    );
    let attribution = profile.attribution.unwrap();
    assert_eq!(attribution.license, "CC BY-NC-SA 4.0");
    assert_eq!(attribution.accepted_at, result.attribution.accepted_at);

    let receipts: CommunityLicenseReceipts =
        serde_json::from_slice(&fs::read(receipts_path(&app)).unwrap()).unwrap();
    assert_eq!(receipts.receipts.len(), 1);
    assert_eq!(receipts.receipts[0].character_id, result.character_id);
    assert_eq!(receipts.receipts[0].source_url, None);
    assert!(!staging_directory(&app)
        .join(format!("{}.vrm", preview.staged_token))
        .exists());
}

#[tokio::test]
async fn confirm_installs_zip_character_package_and_cancel_cleans_staging() {
    let temp = TempDir::new().unwrap();
    let app = temp.path().join("app");
    let pool = migrated_pool().await;
    let source = temp.path().join("Claude-Sister.zip");
    fs::write(&source, zip_fixture()).unwrap();
    let preview = preview_local_source(&app, source.to_str().unwrap()).unwrap();
    assert_eq!(preview.format, FORMAT_ZIP);
    assert_eq!(preview.author, "Zip Artist");
    assert!(preview
        .commercial_note
        .as_deref()
        .unwrap_or_default()
        .contains("non-commercial"));
    assert_eq!(preview.suggested_harness_matchers, vec!["claude*"]);

    let result = confirm_import_in_pool(
        &pool,
        &app,
        ConfirmCommunityImportRequest {
            staged_token: preview.staged_token.clone(),
            license_accepted: true,
            character_name: None,
            harness_matchers: None,
            activate: None,
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(result.format, FORMAT_ZIP);
    assert_eq!(result.name, "Claude-Sister");
    let row: (String, Option<String>, String) = sqlx::query_as(
        "SELECT source_format, template_id, runtime_profile_json FROM characters WHERE id = ?",
    )
    .bind(&result.character_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "template");
    assert_eq!(row.1.as_deref(), Some("community-role"));
    let profile: CharacterRuntimeProfile = serde_json::from_str(&row.2).unwrap();
    assert_eq!(
        profile.attribution.unwrap().license,
        "CC BY-NC-SA 4.0"
    );
    assert!(app
        .join("characters/community-role/1.0.0/character.json")
        .is_file());

    let cancel_source = temp.path().join("Other.zip");
    fs::write(&cancel_source, zip_fixture()).unwrap();
    let staged = preview_local_source(&app, cancel_source.to_str().unwrap()).unwrap();
    let data = staging_directory(&app).join(format!("{}.zip", staged.staged_token));
    assert!(data.is_file());
    remove_staged_files(&app, &staged.staged_token);
    assert!(!data.exists());
    assert!(!staging_directory(&app)
        .join(format!("{}.json", staged.staged_token))
        .exists());
}

#[test]
fn startup_clears_previews_abandoned_by_the_last_run() {
    let root = TempDir::new().unwrap();
    clear_abandoned_staging(root.path());
    let staging = staging_directory(root.path());
    fs::create_dir_all(&staging).unwrap();
    fs::write(staging.join("left-over.zip"), b"zip").unwrap();
    fs::write(receipts_path(root.path()), b"{}").unwrap();
    clear_abandoned_staging(root.path());
    assert!(!staging.exists());
    assert!(receipts_path(root.path()).exists());
}

#[tokio::test]
async fn langcore_folder_imports_as_a_character_bound_to_its_model() {
    let temp = TempDir::new().unwrap();
    let app = temp.path().join("app");
    let pool = migrated_pool().await;
    let source = temp.path().join("sample-girl");
    fs::create_dir_all(source.join("parts")).unwrap();
    fs::write(
        source.join("rig.json"),
        br#"{"canvasWidth":8,"canvasHeight":8,"parts":[{"id":"face","src":"parts/face.png","bounds":{"x":0,"y":0,"w":4,"h":4}}]}"#,
    )
    .unwrap();
    fs::write(
        source.join("parts/face.png"),
        crate::langcore::tests::png(4, 4),
    )
    .unwrap();
    fs::write(
        source.join("pack.json"),
        br#"{"author":"Painter","license":"CC-BY-NC-ND-4.0"}"#,
    )
    .unwrap();

    let preview = preview_local_source(&app, source.to_str().unwrap()).unwrap();
    assert_eq!(preview.format, FORMAT_LANGCORE);
    assert_eq!(preview.author, "Painter");
    assert!(preview.commercial_note.as_deref().unwrap().contains("ND"));
    assert!(!app.join(crate::langcore::LIBRARY_DIR).exists());

    let result = confirm_import_in_pool(
        &pool,
        &app,
        ConfirmCommunityImportRequest {
            staged_token: preview.staged_token,
            license_accepted: true,
            character_name: None,
            harness_matchers: None,
            activate: None,
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(result.format, FORMAT_LANGCORE);
    assert!(crate::langcore::binding(&app, &result.character_id).is_some());
}

#[tokio::test]
async fn langcore_license_file_is_shown_before_import_and_kept_with_the_model() {
    let temp = TempDir::new().unwrap();
    let app = temp.path().join("app");
    let pool = migrated_pool().await;
    let source = temp.path().join("prose-terms");
    fs::create_dir_all(source.join("parts")).unwrap();
    fs::write(
        source.join("rig.json"),
        br#"{"canvasWidth":8,"canvasHeight":8,"parts":[{"id":"face","src":"parts/face.png","bounds":{"x":0,"y":0,"w":4,"h":4}}]}"#,
    )
    .unwrap();
    fs::write(
        source.join("parts/face.png"),
        crate::langcore::tests::png(4, 4),
    )
    .unwrap();
    fs::write(
        source.join("LICENSE.md"),
        "# Terms\nArt by Painter, CC BY-NC-SA 4.0.\n",
    )
    .unwrap();

    let preview = preview_local_source(&app, source.to_str().unwrap()).unwrap();
    assert_eq!(preview.author, "See the pack's license file");
    assert_eq!(
        preview.license_text.as_deref(),
        Some("# Terms\nArt by Painter, CC BY-NC-SA 4.0.")
    );
    assert!(preview.terms_text.contains("license_file_sha256: "));

    confirm_import_in_pool(
        &pool,
        &app,
        ConfirmCommunityImportRequest {
            staged_token: preview.staged_token,
            license_accepted: true,
            character_name: None,
            harness_matchers: None,
            activate: None,
        },
        None,
    )
    .await
    .unwrap();
    let model = crate::langcore::list_models(&app).unwrap().remove(0);
    let kept = app
        .join(crate::langcore::LIBRARY_DIR)
        .join(model.id)
        .join("LICENSE.md");
    assert!(fs::read_to_string(kept).unwrap().contains("Art by Painter"));
}
