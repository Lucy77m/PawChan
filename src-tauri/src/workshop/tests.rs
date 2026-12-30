use super::*;
use crate::harness::protocol::HarnessKind;
use chrono::TimeDelta;

fn event(state: HarnessState) -> HarnessEvent {
    HarnessEvent {
        harness: HarnessKind::ClaudeCode,
        session_id: "s1".to_string(),
        model_name: None,
        state,
        summary: "secret prompt text".to_string(),
        active_subagents: 0,
        timestamp: String::new(),
    }
}

#[test]
fn a_finished_session_becomes_a_book_that_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let workshop = Workshop::open(dir.path());
    let start = Local::now();
    let later = start + TimeDelta::seconds(90);
    assert!(!workshop.observe_harness(&event(HarnessState::Thinking), start));
    assert!(!workshop.observe_harness(&event(HarnessState::Coding), start));
    assert!(workshop.observe_harness(&event(HarnessState::Done), later));
    // A repeated finish without new work shelves nothing.
    assert!(!workshop.observe_harness(&event(HarnessState::Done), later));

    let text = std::fs::read_to_string(dir.path().join("workshop/shelf.json")).unwrap();
    assert!(!text.contains("secret"), "summaries never reach the shelf");
    let books = Workshop::open(dir.path()).objects();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].title, "claude-code");
    assert_eq!((books[0].duration_secs, books[0].tool_count), (90, 1));
}

#[test]
fn a_quick_chat_is_not_a_book_and_one_absence_leaves_one_dream() {
    let dir = tempfile::tempdir().unwrap();
    let workshop = Workshop::open(dir.path());
    let now = Local::now();
    workshop.observe_harness(&event(HarnessState::Thinking), now);
    assert!(!workshop.observe_harness(&event(HarnessState::Done), now));

    workshop.record_fed(ObjectKind::Book, "notes.md", now);
    assert!(!workshop.tick(Some(60), now));
    assert!(workshop.tick(Some(shelf::DREAM_AFTER_SECS), now));
    assert!(!workshop.tick(Some(shelf::DREAM_AFTER_SECS + 10), now));
    assert!(workshop.take_moment(now).is_some());
    assert!(!workshop.tick(Some(5), now));
    assert!(workshop.tick(Some(shelf::DREAM_AFTER_SECS), now));
}

#[test]
fn an_unreadable_shelf_is_set_aside_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workshop/shelf.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "not json").unwrap();
    let workshop = Workshop::open(dir.path());
    assert!(workshop.objects().is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("workshop/shelf.unreadable.json")).unwrap(),
        "not json"
    );
}
