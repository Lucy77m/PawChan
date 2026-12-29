use super::*;
use crate::harness::protocol::{HarnessKind, HarnessState};
use sqlx::sqlite::SqlitePoolOptions;

struct Fixture {
    home: CompanionHome,
    pool: SqlitePool,
    directory: tempfile::TempDir,
}

const ID: &str = "paw-1";

impl Fixture {
    async fn new(mirror: bool) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::ai::database_migrations::run(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO characters (id, name, persona, user_nickname, source_format, created_at, updated_at) \
             VALUES (?, 'Paw', 'kind', 'friend', 'manual', 1, 1)",
        )
        .bind(ID)
        .execute(&pool)
        .await
        .unwrap();
        let home = CompanionHome::new(directory.path().to_path_buf());
        home.set_config(CompanionHomeConfig {
            mirror_enabled: mirror,
            ..Default::default()
        })
        .unwrap();
        let fixture = Self {
            home,
            pool,
            directory,
        };
        fixture.remember("likes cats", "core").await;
        fixture.remember("met on Monday", "ephemeral").await;
        fixture
    }

    async fn remember(&self, content: &str, tier: &str) {
        sqlx::query(
            "INSERT INTO memories (content, embedding, created_at, character_id, tier, status) \
             VALUES (?, x'00', 1, ?, ?, 'active')",
        )
        .bind(content)
        .bind(ID)
        .bind(tier)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    fn path(&self, name: &str) -> PathBuf {
        self.home.folder(ID).join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }

    fn edit(&self, name: &str, from: &str, to: &str) {
        let text = self.read(name);
        assert!(text.contains(from));
        std::fs::write(self.path(name), text.replace(from, to)).unwrap();
    }

    async fn sync(&self) {
        self.home.sync(&self.pool, ID).await.unwrap();
    }

    async fn status(&self) -> CompanionHomeStatus {
        self.home.status(&self.pool, ID).await.unwrap()
    }
}

#[tokio::test]
async fn nothing_is_written_until_the_user_opts_in() {
    let fixture = Fixture::new(false).await;
    fixture.sync().await;
    assert!(!fixture.directory.path().join(FOLDER).exists());
    assert_eq!(fixture.status().await.partner, HomeFileState::Missing);
    assert!(!CompanionHomeConfig::default().mirror_enabled);
}

#[tokio::test]
async fn mirror_follows_the_database_and_keeps_user_text() {
    let fixture = Fixture::new(true).await;
    fixture.sync().await;
    assert!(fixture.read(PARTNER_FILE).contains("likes cats"));
    assert!(fixture.read(SOUL_FILE).contains("kind"));
    let text = fixture.read(PARTNER_FILE);
    std::fs::write(fixture.path(PARTNER_FILE), format!("{text}\nmy footer\n")).unwrap();
    fixture.remember("plays piano", "core").await;
    fixture.sync().await;
    let text = fixture.read(PARTNER_FILE);
    assert!(text.contains("plays piano") && text.ends_with("my footer\n"));
    let status = fixture.status().await;
    assert_eq!(status.partner, HomeFileState::Synced);
    assert!(status.changes.is_empty());
}

#[tokio::test]
async fn edited_files_wait_for_the_user_and_are_not_overwritten() {
    let fixture = Fixture::new(true).await;
    fixture.sync().await;
    fixture.edit(PARTNER_FILE, "likes cats", "likes dogs");
    fixture.edit(SOUL_FILE, "kind", "bold");
    fixture.remember("plays piano", "core").await;
    fixture.sync().await;
    assert!(fixture.read(PARTNER_FILE).contains("likes dogs"));
    let status = fixture.status().await;
    assert_eq!(
        (status.soul, status.partner),
        (HomeFileState::Pending, HomeFileState::Pending)
    );
    assert_eq!(status.changes.len(), 2);

    let confirmed = fixture
        .home
        .confirmed_changes(&fixture.pool, ID, &status.fingerprint)
        .await
        .unwrap();
    assert_eq!(confirmed, status.changes);
    fixture.edit(PARTNER_FILE, "likes dogs", "likes birds");
    let stale = fixture
        .home
        .confirmed_changes(&fixture.pool, ID, &status.fingerprint)
        .await;
    assert!(matches!(stale, Err(KokoroError::Validation(_))));

    // Once the database matches the file, mirroring resumes by itself.
    sqlx::query("UPDATE memories SET content = 'likes birds' WHERE id = 1")
        .execute(&fixture.pool)
        .await
        .unwrap();
    fixture.sync().await;
    assert!(fixture.read(PARTNER_FILE).contains("plays piano"));
}

#[tokio::test]
async fn discarding_edits_keeps_a_copy() {
    let fixture = Fixture::new(true).await;
    fixture.sync().await;
    fixture.edit(PARTNER_FILE, "likes cats", "likes dogs");
    std::fs::write(fixture.path(SOUL_FILE), "all gone").unwrap();
    assert_eq!(fixture.status().await.soul, HomeFileState::Damaged);
    fixture.sync().await;
    assert_eq!(fixture.read(SOUL_FILE), "all gone");

    fixture.home.discard_edits(&fixture.pool, ID).await.unwrap();
    assert!(fixture.read(PARTNER_FILE).contains("likes cats"));
    assert!(fixture.read(SOUL_FILE).contains("kind"));
    let copies: Vec<String> = std::fs::read_dir(fixture.home.folder(ID))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".bak.md"))
        .map(|name| fixture.read(&name))
        .collect();
    assert_eq!(copies.len(), 2);
    assert!(copies.iter().any(|text| text.contains("likes dogs")));
    assert!(copies.iter().any(|text| text == "all gone"));
}

#[tokio::test]
async fn notebook_counts_days_and_keeps_notes() {
    let fixture = Fixture::new(true).await;
    let now = Local::now();
    sqlx::query("INSERT INTO conversations (id, character_id, created_at, updated_at) VALUES ('c', ?, 'x', 'x')")
        .bind(ID)
        .execute(&fixture.pool)
        .await
        .unwrap();
    for (role, at) in [
        ("user", now.to_utc().to_rfc3339()),
        ("assistant", now.to_utc().to_rfc3339()),
        ("user", "not a date".to_string()),
    ] {
        sqlx::query("INSERT INTO conversation_messages (conversation_id, role, content, created_at) VALUES ('c', ?, 'hi', ?)")
            .bind(role)
            .bind(at)
            .execute(&fixture.pool)
            .await
            .unwrap();
    }
    fixture.home.record_touch(ID);
    fixture.home.record_event(
        ID,
        &HarnessEvent {
            harness: HarnessKind::Codex,
            session_id: "s".into(),
            model_name: None,
            state: HarnessState::Done,
            summary: "secret".into(),
            active_subagents: 0,
            timestamp: String::new(),
        },
        now,
    );
    fixture.home.flush().await;
    assert!(!fixture.read(JOURNAL_FILE).contains("secret"));

    // A restart reads the counts back.
    let home = CompanionHome::new(fixture.directory.path().to_path_buf());
    let view = home.notebook(&fixture.pool, ID).await.unwrap();
    assert_eq!(view.days.len(), 1);
    assert_eq!((view.days[0].chats, view.days[0].touches), (1, 1));
    assert_eq!(view.days[0].tasks["codex"], 1);

    let today = view.today.clone();
    home.save_note(&fixture.pool, ID, &today, "dinner!")
        .await
        .unwrap();
    fixture.home.record_touch(ID);
    fixture.sync().await;
    assert_eq!(home.note(ID, &today).await.unwrap(), "dinner!");
    assert!(fixture
        .read(&format!("{NOTEBOOK_FOLDER}/{today}.md"))
        .contains("Pats and pokes: 2"));
    assert_eq!(home.note(ID, "2020-01-01").await.unwrap(), "");
    for bad in ["../x", "2026-13-01", ""] {
        assert!(home.note(ID, bad).await.is_err());
    }
}

#[tokio::test]
async fn deleting_a_character_removes_only_its_home() {
    let fixture = Fixture::new(true).await;
    fixture.sync().await;
    let other = fixture.home.folder("someone-else");
    std::fs::create_dir_all(&other).unwrap();
    fixture.home.record_touch(ID);
    sqlx::query("DELETE FROM characters WHERE id = ?")
        .bind(ID)
        .execute(&fixture.pool)
        .await
        .unwrap();
    fixture.home.forget_character(ID).await;
    fixture.home.flush().await;
    fixture.sync().await;
    assert!(!fixture.home.folder(ID).exists());
    assert!(other.exists());
}

#[test]
fn odd_character_ids_stay_inside_the_profile() {
    let home = CompanionHome::new(PathBuf::from("profile"));
    for id in ["../../evil", "a/b", "", "角色", "C:\\x"] {
        let folder = home.folder(id);
        assert!(folder.starts_with(Path::new("profile").join(FOLDER)));
        assert!(folder
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("id-"));
    }
    assert!(home.folder("Paw_1").ends_with("Paw_1"));
}
