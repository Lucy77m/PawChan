// pattern: Functional Core
//! The bookshelf: finished harness sessions and fed files become books and keepsakes, long absences
//! leave dreams, and now and then an old book is picked up again. Adapted from FEIXUE
//! `desktop_pet/world.py` and `companions/dreams.py` (MIT, Copyright (c) 2026 Lucy77m).
//!
//! Only names and counts are kept: never prompts, replies, file contents or paths.

use serde::{Deserialize, Serialize};

const SHELF_SLOTS: usize = 20;
const MAX_OBJECTS: usize = 500;
const MAX_TITLE_CHARS: usize = 120;
const HOUR: i64 = 60 * 60;
/// A book has to have rested this long before it counts as old.
const REVISIT_AGE: i64 = 24 * HOUR;
const REVISIT_GAP: i64 = 6 * HOUR;
const REVISITS_PER_DAY: u32 = 2;
/// One dream per absence, after the user has been away this long.
pub const DREAM_AFTER_SECS: i64 = 15 * 60;
pub const DREAM_TEMPLATES: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectKind {
    /// A finished harness session or a fed document.
    Book,
    /// A fed picture.
    Keepsake,
    Dream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectSource {
    Harness,
    Fed,
    Dream,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct WorkshopObject {
    pub id: String,
    pub kind: ObjectKind,
    pub source: ObjectSource,
    /// A harness id, a file name, or for a dream the title it is about.
    pub title: String,
    /// Books are shelved next to others with the same key.
    pub group: String,
    /// The shelf position, or `None` once the book moved to the archive.
    pub slot: Option<u32>,
    #[serde(default)]
    pub duration_secs: u32,
    #[serde(default)]
    pub tool_count: u32,
    /// Which dream sentence to show.
    #[serde(default)]
    pub template: u8,
    pub created_at: i32,
    #[serde(default)]
    pub revisited_at: Option<i32>,
    #[serde(default)]
    pub revisit_count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Shelf {
    #[serde(default)]
    pub objects: Vec<WorkshopObject>,
    #[serde(default)]
    revisit_day: i32,
    #[serde(default)]
    revisits_today: u32,
    #[serde(default)]
    last_revisit_at: Option<i32>,
    /// A dream nobody has heard yet.
    #[serde(default)]
    pending_dream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum MomentKind {
    Dream,
    Revisit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WorkshopMoment {
    pub kind: MomentKind,
    pub object: WorkshopObject,
}

fn seconds(at: i64) -> i32 {
    i32::try_from(at).unwrap_or(i32::MAX)
}

/// A new thing for the shelf; the caller fills in the counts.
pub fn object(kind: ObjectKind, source: ObjectSource, title: &str, now: i64) -> WorkshopObject {
    let title: String = title.chars().take(MAX_TITLE_CHARS).collect();
    WorkshopObject {
        id: uuid::Uuid::new_v4().simple().to_string(),
        kind,
        source,
        group: match source {
            ObjectSource::Harness => title.clone(),
            ObjectSource::Fed => "fed".to_string(),
            ObjectSource::Dream => "dream".to_string(),
        },
        title,
        slot: None,
        duration_secs: 0,
        tool_count: 0,
        template: 0,
        created_at: seconds(now),
        revisited_at: None,
        revisit_count: 0,
    }
}

impl Shelf {
    pub fn add(&mut self, object: WorkshopObject) {
        self.objects.push(object);
        if self.objects.len() > MAX_OBJECTS {
            let excess = self.objects.len() - MAX_OBJECTS;
            self.objects.drain(..excess);
        }
        self.arrange();
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.objects.len();
        self.objects.retain(|object| object.id != id);
        self.arrange();
        before != self.objects.len()
    }

    /// Books of one group stand together, the group touched last first. What does not fit is
    /// archived, oldest groups first.
    fn arrange(&mut self) {
        let mut latest: std::collections::HashMap<&str, i32> = Default::default();
        for object in &self.objects {
            let entry = latest
                .entry(object.group.as_str())
                .or_insert(object.created_at);
            *entry = (*entry).max(object.created_at);
        }
        let mut order: Vec<usize> = (0..self.objects.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.objects[a], &self.objects[b]);
            latest[b.group.as_str()]
                .cmp(&latest[a.group.as_str()])
                .then_with(|| a.group.cmp(&b.group))
                // Newest first inside a group, so a full shelf drops the oldest.
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
        for (position, index) in order.into_iter().enumerate() {
            self.objects[index].slot =
                (position < SHELF_SLOTS).then(|| u32::try_from(position).unwrap_or_default());
        }
    }

    /// Makes one dream about something on the shelf. Returns false when there is nothing to
    /// dream about or the last dream is still unheard.
    pub fn dream(&mut self, now: i64, roll: u32) -> bool {
        if self.pending_dream.is_some() {
            return false;
        }
        let subjects: Vec<&WorkshopObject> = self
            .objects
            .iter()
            .filter(|object| object.kind != ObjectKind::Dream)
            .collect();
        if subjects.is_empty() {
            return false;
        }
        let subject = subjects[roll as usize % subjects.len()].title.clone();
        let mut dream = object(ObjectKind::Dream, ObjectSource::Dream, &subject, now);
        dream.template = (roll % u32::from(DREAM_TEMPLATES)) as u8;
        self.pending_dream = Some(dream.id.clone());
        self.add(dream);
        true
    }

    fn pick_revisit(&self, now: i64, group: Option<&str>) -> Option<usize> {
        self.objects
            .iter()
            .enumerate()
            .filter(|(_, object)| object.slot.is_some() && object.kind != ObjectKind::Dream)
            .filter_map(|(index, object)| {
                let rested = now - i64::from(object.revisited_at.unwrap_or(object.created_at));
                if rested < REVISIT_AGE {
                    return None;
                }
                let related = if group == Some(object.group.as_str()) {
                    1000
                } else {
                    0
                };
                let score =
                    related + (rested / HOUR).min(720) - i64::from(object.revisit_count) * 18;
                Some((score, index))
            })
            .max_by_key(|(score, _)| *score)
            .map(|(_, index)| index)
    }

    /// Something to say now that the user is here: an unheard dream first, otherwise an old book,
    /// at most twice a day and six hours apart. `day` is the local calendar day.
    pub fn take_moment(
        &mut self,
        now: i64,
        day: i32,
        group: Option<&str>,
    ) -> Option<WorkshopMoment> {
        if let Some(id) = self.pending_dream.take() {
            if let Some(dream) = self.objects.iter().find(|object| object.id == id) {
                return Some(WorkshopMoment {
                    kind: MomentKind::Dream,
                    object: dream.clone(),
                });
            }
        }
        if self.revisit_day != day {
            self.revisit_day = day;
            self.revisits_today = 0;
        }
        if self.revisits_today >= REVISITS_PER_DAY
            || self
                .last_revisit_at
                .is_some_and(|last| now - i64::from(last) < REVISIT_GAP)
        {
            return None;
        }
        let index = self.pick_revisit(now, group)?;
        self.revisits_today += 1;
        self.last_revisit_at = Some(seconds(now));
        let object = &mut self.objects[index];
        object.revisited_at = Some(seconds(now));
        object.revisit_count += 1;
        Some(WorkshopMoment {
            kind: MomentKind::Revisit,
            object: object.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn book(title: &str, at: i64) -> WorkshopObject {
        object(ObjectKind::Book, ObjectSource::Harness, title, at)
    }

    #[test]
    fn a_full_shelf_keeps_groups_together_and_archives_the_oldest() {
        let mut shelf = Shelf::default();
        for index in 0..SHELF_SLOTS as i64 {
            shelf.add(book("codex", NOW + index));
        }
        shelf.add(book("claude-code", NOW + 100));
        let slot = |shelf: &Shelf, at: i64| {
            shelf
                .objects
                .iter()
                .find(|object| i64::from(object.created_at) == at)
                .unwrap()
                .slot
        };
        assert_eq!(slot(&shelf, NOW + 100), Some(0));
        assert_eq!(slot(&shelf, NOW + 19), Some(1));
        assert_eq!(slot(&shelf, NOW), None);
        let newest = shelf.objects.last().unwrap().id.clone();
        assert!(shelf.remove(&newest));
        assert_eq!(slot(&shelf, NOW), Some(19));
    }

    #[test]
    fn old_books_return_at_most_twice_a_day_and_related_ones_first() {
        let mut shelf = Shelf::default();
        shelf.add(book("codex", NOW - 100 * HOUR));
        shelf.add(book("claude-code", NOW - 30 * HOUR));
        shelf.add(book("cursor", NOW - HOUR));
        let first = shelf.take_moment(NOW, 1, Some("claude-code")).unwrap();
        assert_eq!(first.kind, MomentKind::Revisit);
        assert_eq!(first.object.title, "claude-code");
        assert_eq!(first.object.revisit_count, 1);
        assert!(shelf.take_moment(NOW + HOUR, 1, None).is_none());
        let second = shelf.take_moment(NOW + 7 * HOUR, 1, None).unwrap();
        assert_eq!(second.object.title, "codex");
        assert!(shelf.take_moment(NOW + 14 * HOUR, 1, None).is_none());
        assert!(shelf.take_moment(NOW + 40 * HOUR, 2, None).is_some());
    }

    #[test]
    fn a_dream_is_heard_once_and_only_one_waits() {
        let mut shelf = Shelf::default();
        assert!(!shelf.dream(NOW, 3));
        shelf.add(book("notes.md", NOW));
        assert!(shelf.dream(NOW, 3));
        assert!(!shelf.dream(NOW, 4));
        let moment = shelf.take_moment(NOW, 1, None).unwrap();
        assert_eq!(moment.kind, MomentKind::Dream);
        assert_eq!(
            (moment.object.title.as_str(), moment.object.template),
            ("notes.md", 3)
        );
        assert!(shelf.take_moment(NOW, 1, None).is_none());
    }
}
