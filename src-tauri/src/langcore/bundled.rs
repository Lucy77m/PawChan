//! Bundled LangCore default character. The artwork stays under its own
//! CC BY-NC-SA 4.0 license in `characters/deepseek/`.

use super::{binding, install, invalid, read_folder, set_binding, LangcoreModelInfo};
use crate::commands::characters::CreateCharacterRequest;
use crate::error::KokoroResult;
use serde::Deserialize;
use sqlx::SqlitePool;
use std::fs;
use std::path::Path;

pub(crate) const BUNDLED_CHARACTER_ID: &str = "deepseek";
const BUNDLED_FOLDER: &str = "deepseek";
const METADATA_FILE: &str = "bundled.json";

#[derive(Debug, Clone, Deserialize)]
struct BundledCharacterMeta {
    name: String,
    description: String,
    persona: String,
    greeting: String,
    #[serde(default)]
    harness_matchers: Vec<String>,
}

pub(crate) struct BundledCharacter {
    pub character_id: String,
    pub model: LangcoreModelInfo,
}

fn read_metadata(folder: &Path) -> KokoroResult<BundledCharacterMeta> {
    let bytes = fs::read(folder.join(METADATA_FILE))
        .map_err(|_| invalid("bundled LangCore character metadata is missing"))?;
    let meta: BundledCharacterMeta = serde_json::from_slice(&bytes)
        .map_err(|_| invalid("bundled LangCore character metadata is invalid"))?;
    if meta.name.trim().is_empty() || meta.persona.trim().is_empty() {
        return Err(invalid("bundled LangCore character metadata is incomplete"));
    }
    Ok(meta)
}

/// Install the bundled DeepSeek LangCore model and make sure a character
/// record exists and is bound to it. An existing user-edited character is kept.
pub(crate) async fn ensure_bundled_character(
    pool: &SqlitePool,
    app_data: &Path,
    characters_root: &Path,
) -> KokoroResult<Option<BundledCharacter>> {
    let folder = characters_root.join(BUNDLED_FOLDER);
    if !folder.is_dir() {
        return Ok(None);
    }
    let meta = read_metadata(&folder)?;
    let pack = read_folder(&folder)?;
    let model = install(app_data, &pack)?;

    let existing: Option<String> = sqlx::query_scalar(
        "SELECT id FROM characters WHERE id = ? OR lower(name) = lower(?) \
         ORDER BY CASE WHEN id = ? THEN 0 ELSE 1 END, created_at ASC LIMIT 1",
    )
    .bind(BUNDLED_CHARACTER_ID)
    .bind(&meta.name)
    .bind(BUNDLED_CHARACTER_ID)
    .fetch_optional(pool)
    .await?;

    let character_id = match existing {
        Some(id) => id,
        None => {
            let now = chrono::Utc::now().timestamp_millis();
            let runtime = serde_json::json!({ "harness_matchers": meta.harness_matchers });
            crate::commands::characters::create_character_in_pool(
                pool,
                CreateCharacterRequest {
                    id: BUNDLED_CHARACTER_ID.to_string(),
                    name: meta.name.clone(),
                    persona: meta.persona,
                    user_nickname: "User".to_string(),
                    source_format: "manual".to_string(),
                    created_at: now,
                    updated_at: now,
                    template_id: None,
                    template_version: None,
                    template_snapshot_json: None,
                    description: meta.description,
                    avatar_path: None,
                    greeting: meta.greeting,
                    example_dialogue: String::new(),
                    runtime_profile_json: runtime.to_string(),
                    user_modified_at: None,
                },
            )
            .await?;
            BUNDLED_CHARACTER_ID.to_string()
        }
    };

    if binding(app_data, &character_id).is_none() {
        set_binding(app_data, &character_id, Some(&model.id))?;
    }
    Ok(Some(BundledCharacter {
        character_id,
        model,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use tempfile::TempDir;

    async fn migrated_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    fn write_bundle(root: &Path) {
        let folder = root.join("deepseek");
        fs::create_dir_all(folder.join("parts")).unwrap();
        fs::write(
            folder.join("rig.json"),
            br#"{"canvasWidth":8,"canvasHeight":8,"parts":[{"id":"face","src":"parts/face.png","bounds":{"x":0,"y":0,"w":4,"h":4}}]}"#,
        )
        .unwrap();
        fs::write(
            folder.join("parts/face.png"),
            crate::langcore::tests::png(4, 4),
        )
        .unwrap();
        fs::write(
            folder.join("pack.json"),
            serde_json::json!({
                "name": "DeepSeek娘",
                "author": "Artist",
                "license": "CC BY-NC-SA 4.0"
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            folder.join("bundled.json"),
            serde_json::json!({
                "name": "DeepSeek娘",
                "description": "Bundled companion",
                "persona": "You are DeepSeek娘.",
                "greeting": "Hi",
                "harness_matchers": ["deepseek*"]
            })
            .to_string(),
        )
        .unwrap();
        fs::write(folder.join("LICENSE.md"), "CC BY-NC-SA 4.0").unwrap();
    }

    #[tokio::test]
    async fn installs_bundled_character_once_and_binds_its_model() {
        let temp = TempDir::new().unwrap();
        let app = temp.path().join("app");
        let characters_root = temp.path().join("characters");
        write_bundle(&characters_root);
        let pool = migrated_pool().await;

        let first = ensure_bundled_character(&pool, &app, &characters_root)
            .await
            .unwrap()
            .expect("bundled character");
        assert_eq!(first.character_id, BUNDLED_CHARACTER_ID);
        assert_eq!(first.model.name, "DeepSeek娘");
        assert_eq!(binding(&app, BUNDLED_CHARACTER_ID).as_deref(), Some(first.model.id.as_str()));
        let runtime: String = sqlx::query_scalar("SELECT runtime_profile_json FROM characters WHERE id = ?")
            .bind(BUNDLED_CHARACTER_ID)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(runtime.contains("deepseek*"));

        sqlx::query("UPDATE characters SET name = 'My Custom' WHERE id = ?")
            .bind(BUNDLED_CHARACTER_ID)
            .execute(&pool)
            .await
            .unwrap();
        let second = ensure_bundled_character(&pool, &app, &characters_root)
            .await
            .unwrap()
            .expect("bundled character");
        assert_eq!(second.character_id, BUNDLED_CHARACTER_ID);
        let (count, name): (i64, String) = sqlx::query_as("SELECT COUNT(*), MAX(name) FROM characters")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(name, "My Custom");
    }

    #[tokio::test]
    async fn repository_bundle_installs_with_attribution() {
        let temp = TempDir::new().unwrap();
        let pool = migrated_pool().await;
        let bundled = ensure_bundled_character(&pool, temp.path(), Path::new("../characters"))
            .await
            .unwrap()
            .expect("repository bundle");
        assert_eq!(bundled.model.name, "DeepSeek娘");
        assert_eq!(bundled.model.part_count, 39);
        assert_eq!(bundled.model.license.as_deref(), Some("CC BY-NC-SA 4.0"));
        let notice = fs::read_to_string(
            temp.path()
                .join(super::super::LIBRARY_DIR)
                .join(&bundled.model.id)
                .join("LICENSE.md"),
        )
        .unwrap();
        assert!(notice.contains("CC BY-NC-SA 4.0"));
    }

    #[tokio::test]
    async fn reuses_an_existing_character_named_deepseek() {
        let temp = TempDir::new().unwrap();
        let app = temp.path().join("app");
        let characters_root = temp.path().join("characters");
        write_bundle(&characters_root);
        let pool = migrated_pool().await;
        sqlx::query(
            "INSERT INTO characters(id, name, persona, user_nickname, created_at, updated_at) \
             VALUES ('community-1', 'DeepSeek娘', 'persona', 'User', 1, 1)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let bundled = ensure_bundled_character(&pool, &app, &characters_root)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(bundled.character_id, "community-1");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM characters")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        assert!(binding(&app, "community-1").is_some());
    }
}
