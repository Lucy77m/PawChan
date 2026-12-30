use super::*;
use serde_json::json;

pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes
}

fn rig(src: &str) -> Value {
    json!({
        "modelName": "sample-rig", "canvasWidth": 64, "canvasHeight": 96,
        "parts": [{"id": "face_base", "src": src, "bounds": {"x": 1, "y": 2, "w": 3, "h": 4}, "zIndex": 0}]
    })
}

fn zip_of(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn sample_zip() -> Vec<u8> {
    zip_of(&[
        (
            "repo/langcore.json",
            br#"{"author":"Artist","license":"CC-BY-NC-ND-4.0","name":{"en":"Package"}}"#.to_vec(),
        ),
        (
            "repo/characters/a/pack.json",
            br#"{"i18n":{"en":{"name":"Sample Girl"}}}"#.to_vec(),
        ),
        (
            "repo/characters/a/rig.json",
            serde_json::to_vec(&rig("./characters/a/parts/face.png")).unwrap(),
        ),
        ("repo/characters/a/parts/face.png", png(3, 4)),
    ])
}

#[test]
fn zip_pack_is_normalized_with_attribution_from_its_manifests() {
    let bytes = sample_zip();
    assert!(looks_like_pack(&bytes));
    let pack = read_zip(&bytes).unwrap();
    assert_eq!(pack.meta.name.as_deref(), Some("Sample Girl"));
    assert_eq!(pack.meta.author.as_deref(), Some("Artist"));
    assert_eq!(pack.meta.license.as_deref(), Some("CC-BY-NC-ND-4.0"));
    assert_eq!(pack.rig["parts"][0]["src"], "parts/face.png");

    // Staging and reading back keeps the same content and attribution.
    let again = read_zip(&to_zip(&pack).unwrap()).unwrap();
    assert_eq!(again.meta, pack.meta);
    assert_eq!(content_id(&again).unwrap(), content_id(&pack).unwrap());
}

#[test]
fn character_packages_are_not_mistaken_for_langcore() {
    let bytes = zip_of(&[
        ("character.json", b"{}".to_vec()),
        ("rig.json", b"{}".to_vec()),
    ]);
    assert!(!looks_like_pack(&bytes));
    assert!(!looks_like_pack(b"not a zip"));
}

#[test]
fn unsafe_or_broken_packs_are_rejected() {
    for src in [
        "../secret.png",
        "parts/../../x.png",
        "parts/x.exe",
        "other/x.png",
        "parts/.hidden.png",
    ] {
        assert!(normalize_rig(rig(src)).is_err(), "{src}");
    }
    let mut oversized = rig("parts/a.png");
    oversized["canvasWidth"] = json!(100_000);
    assert!(normalize_rig(oversized).is_err());
    let mut empty = rig("parts/a.png");
    empty["parts"] = json!([]);
    assert!(normalize_rig(empty).is_err());

    let missing = zip_of(&[("rig.json", serde_json::to_vec(&rig("parts/a.png")).unwrap())]);
    assert!(read_zip(&missing).is_err());
    let not_png = zip_of(&[
        ("rig.json", serde_json::to_vec(&rig("parts/a.png")).unwrap()),
        ("parts/a.png", b"GIF89a".to_vec()),
    ]);
    assert!(read_zip(&not_png).is_err());
    let huge = zip_of(&[
        ("rig.json", serde_json::to_vec(&rig("parts/a.png")).unwrap()),
        ("parts/a.png", png(9000, 9000)),
    ]);
    assert!(read_zip(&huge).is_err());
}

#[test]
fn folder_install_list_bind_and_delete_round_trip() {
    let source = tempfile::tempdir().unwrap();
    let character = source.path().join("characters").join("a");
    fs::create_dir_all(character.join("parts")).unwrap();
    fs::write(
        character.join("rig.json"),
        serde_json::to_vec(&rig("parts/face.png")).unwrap(),
    )
    .unwrap();
    fs::write(character.join("parts").join("face.png"), png(3, 4)).unwrap();
    fs::write(source.path().join("langcore.json"), br#"{"license":"MIT"}"#).unwrap();

    let pack = read_folder(source.path()).unwrap();
    assert_eq!(pack.meta.name.as_deref(), Some("sample-rig"));
    assert_eq!(pack.meta.license.as_deref(), Some("MIT"));

    let app_data = tempfile::tempdir().unwrap();
    let info = install(app_data.path(), &pack).unwrap();
    assert!(is_valid_model_id(&info.id));
    assert_eq!(install(app_data.path(), &pack).unwrap(), info);
    assert_eq!(list_models(app_data.path()).unwrap(), vec![info.clone()]);
    assert_eq!(
        read_part(app_data.path(), &info.id, "face.png").unwrap(),
        png(3, 4)
    );
    assert!(read_part(app_data.path(), &info.id, "../info.json").is_err());

    set_binding(app_data.path(), "char-1", Some(&info.id)).unwrap();
    assert_eq!(binding(app_data.path(), "char-1"), Some(info.id.clone()));
    assert!(set_binding(app_data.path(), "char-1", Some(&"0".repeat(64))).is_err());

    delete_model(app_data.path(), &info.id).unwrap();
    assert!(list_models(app_data.path()).unwrap().is_empty());
    assert_eq!(binding(app_data.path(), "char-1"), None);
}

#[test]
fn folders_with_several_characters_need_a_narrower_choice() {
    let source = tempfile::tempdir().unwrap();
    for name in ["a", "b"] {
        fs::create_dir_all(source.path().join(name)).unwrap();
        fs::write(source.path().join(name).join("rig.json"), b"{}").unwrap();
    }
    assert!(read_folder(source.path()).is_err());
}
