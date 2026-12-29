// pattern: Functional Core
//! Rendering, parsing and comparing `soul.md`, `PARTNER.md` and notebook pages.
//!
//! PawChan owns only the text between its own HTML comment markers. Everything
//! outside them belongs to the user and is carried over unchanged.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum HomeLanguage {
    #[default]
    En,
    Zh,
}

impl HomeLanguage {
    fn pick(self, en: &'static str, zh: &'static str) -> &'static str {
        match self {
            Self::En => en,
            Self::Zh => zh,
        }
    }
}

pub(crate) fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub(crate) fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn open_marker(name: &str) -> String {
    format!("<!-- pawchan:{name} -->")
}

fn close_marker(name: &str) -> String {
    format!("<!-- /pawchan:{name} -->")
}

/// User text must never look like one of PawChan's markers.
fn escape_markers(text: &str) -> String {
    text.replace("<!-- pawchan:", "<!-- pawchan ")
        .replace("<!-- /pawchan:", "<!-- /pawchan ")
}

/// The text between a pair of markers. `None` when the pair is missing,
/// repeated or out of order, so a damaged file is never guessed at.
pub(crate) fn block<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (open, close) = (open_marker(name), close_marker(name));
    if text.matches(&open).count() != 1 || text.matches(&close).count() != 1 {
        return None;
    }
    let start = text.find(&open)? + open.len();
    let end = text.find(&close)?;
    (start <= end).then(|| text[start..end].trim_matches('\n'))
}

pub(crate) fn replace_block(text: &str, name: &str, body: &str) -> Option<String> {
    block(text, name)?;
    let (open, close) = (open_marker(name), close_marker(name));
    let start = text.find(&open)? + open.len();
    let end = text.find(&close)?;
    Some(format!(
        "{}\n{}\n{}",
        &text[..start],
        body.trim_matches('\n'),
        &text[end..]
    ))
}

fn new_block(name: &str, body: &str) -> String {
    format!(
        "{}\n{}\n{}\n",
        open_marker(name),
        body.trim_matches('\n'),
        close_marker(name)
    )
}

// ── soul.md ─────────────────────────────────────────────

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Soul {
    pub persona: String,
    pub nickname: String,
    pub examples: String,
}

pub(crate) const SOUL_FIELDS: [&str; 3] = ["persona", "nickname", "examples"];

impl Soul {
    /// The form a value has after one trip through the file.
    pub(crate) fn normalized(&self) -> Self {
        let clean = |text: &str| {
            escape_markers(&normalize_newlines(text))
                .trim_matches('\n')
                .trim_end()
                .to_string()
        };
        Self {
            persona: clean(&self.persona),
            nickname: clean(&self.nickname),
            examples: clean(&self.examples),
        }
    }

    pub(crate) fn field(&self, name: &str) -> &str {
        match name {
            "persona" => &self.persona,
            "nickname" => &self.nickname,
            _ => &self.examples,
        }
    }

    pub(crate) fn field_mut(&mut self, name: &str) -> &mut String {
        match name {
            "persona" => &mut self.persona,
            "nickname" => &mut self.nickname,
            _ => &mut self.examples,
        }
    }
}

pub(crate) fn new_soul_file(character: &str, soul: &Soul, language: HomeLanguage) -> String {
    let soul = soul.normalized();
    let title = character.replace('\n', " ");
    let mut text = format!(
        "# {title}\n\n{}\n",
        language.pick(
            "> Who your companion is. Edit the text between the comment markers, then apply the change in PawChan.",
            "> 这是伙伴的灵魂设定。修改注释标记之间的文字，再回到 PawChan 里应用。",
        )
    );
    for (name, heading) in [
        ("persona", language.pick("Persona", "人设")),
        (
            "nickname",
            language.pick("What they call you", "对你的称呼"),
        ),
        ("examples", language.pick("How they talk", "说话示例")),
    ] {
        text.push_str(&format!(
            "\n## {heading}\n\n{}",
            new_block(name, soul.field(name))
        ));
    }
    text
}

pub(crate) fn update_soul_file(text: &str, soul: &Soul) -> Option<String> {
    let soul = soul.normalized();
    SOUL_FIELDS.iter().try_fold(text.to_string(), |text, name| {
        replace_block(&text, name, soul.field(name))
    })
}

pub(crate) fn parse_soul(text: &str) -> Option<Soul> {
    Some(
        Soul {
            persona: block(text, "persona")?.to_string(),
            nickname: block(text, "nickname")?.to_string(),
            examples: block(text, "examples")?.to_string(),
        }
        .normalized(),
    )
}

// ── PARTNER.md ──────────────────────────────────────────

pub(crate) const MEMORIES: &str = "memories";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum MemoryTier {
    Core,
    Ephemeral,
}

impl MemoryTier {
    pub(crate) fn from_db(value: &str) -> Self {
        if value == "core" {
            Self::Core
        } else {
            Self::Ephemeral
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Ephemeral => "ephemeral",
        }
    }

    /// Storage derives the tier of a new or edited memory from its importance.
    pub(crate) fn default_importance(self) -> f64 {
        match self {
            Self::Core => 0.9,
            Self::Ephemeral => 0.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MemoryItem {
    pub content: String,
    pub tier: MemoryTier,
}

pub(crate) type MemoryMap = BTreeMap<i64, MemoryItem>;

/// Collapse a memory to the form it has after one trip through the file.
pub(crate) fn normalize_content(content: &str) -> String {
    let text = escape_markers(&normalize_newlines(content));
    text.trim()
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

fn section_line(tier: MemoryTier) -> String {
    open_marker(&format!("section={}", tier.as_str()))
}

pub(crate) fn render_memories(memories: &MemoryMap, language: HomeLanguage) -> String {
    let mut out = String::new();
    for (tier, heading) in [
        (
            MemoryTier::Core,
            language.pick("Always remember", "一直记得"),
        ),
        (
            MemoryTier::Ephemeral,
            language.pick("Fades with time", "会随时间淡去"),
        ),
    ] {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("## {heading}\n{}\n\n", section_line(tier)));
        for (id, item) in memories.iter().filter(|(_, item)| item.tier == tier) {
            let content = normalize_content(&item.content);
            let mut lines = content.lines();
            out.push_str(&format!(
                "- {} <!-- pawchan:id={id} -->\n",
                lines.next().unwrap_or_default()
            ));
            for line in lines {
                if line.is_empty() {
                    out.push('\n');
                } else {
                    out.push_str(&format!("  {line}\n"));
                }
            }
        }
    }
    out.trim_end().to_string()
}

pub(crate) fn new_partner_file(
    character: &str,
    memories: &MemoryMap,
    language: HomeLanguage,
) -> String {
    let character = character.replace('\n', " ");
    let (title, hint) = match language {
        HomeLanguage::En => (
            format!("What {character} remembers about you"),
            "> Edit, move, add or delete lines between the comment markers, then apply the change in PawChan. Text outside the markers is yours and is never touched.",
        ),
        HomeLanguage::Zh => (
            format!("{character}记得的你"),
            "> 可以在注释标记之间修改、移动、新增或删除条目，再回到 PawChan 里应用。标记之外的文字属于你，PawChan 不会改动。",
        ),
    };
    format!(
        "# {title}\n\n{hint}\n\n{}",
        new_block(MEMORIES, &render_memories(memories, language))
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileMemory {
    pub id: Option<i64>,
    pub item: MemoryItem,
}

/// `None` when the managed block or one of its sections is damaged.
pub(crate) fn parse_partner(text: &str) -> Option<Vec<FileMemory>> {
    let body = block(text, MEMORIES)?;
    for tier in [MemoryTier::Core, MemoryTier::Ephemeral] {
        if body.matches(&section_line(tier)).count() != 1 {
            return None;
        }
    }
    let mut tier = MemoryTier::Core;
    let mut items: Vec<FileMemory> = Vec::new();
    // Blank lines count only when an indented line follows them.
    let mut open_item = false;
    let mut blanks = 0;
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blanks += 1;
            continue;
        }
        if trimmed == section_line(MemoryTier::Core) {
            (tier, open_item, blanks) = (MemoryTier::Core, false, 0);
            continue;
        }
        if trimmed == section_line(MemoryTier::Ephemeral) {
            (tier, open_item, blanks) = (MemoryTier::Ephemeral, false, 0);
            continue;
        }
        if line.starts_with([' ', '\t']) && open_item {
            if let Some(last) = items.last_mut() {
                let line = line
                    .strip_prefix("  ")
                    .or_else(|| line.strip_prefix('\t'))
                    .unwrap_or(trimmed);
                last.item.content.push_str(&"\n".repeat(blanks + 1));
                last.item.content.push_str(line.trim_end());
            }
            blanks = 0;
            continue;
        }
        blanks = 0;
        if trimmed.starts_with('#') {
            open_item = false;
            continue;
        }
        // A plain paragraph is a new memory too; dropping it would lose text.
        let entry = ["- ", "* ", "+ "]
            .iter()
            .find_map(|bullet| trimmed.strip_prefix(bullet))
            .unwrap_or(trimmed);
        let (content, id) = split_id(entry);
        if matches!(content, "" | "-" | "*" | "+") {
            open_item = false;
            continue;
        }
        items.push(FileMemory {
            id,
            item: MemoryItem {
                content: content.to_string(),
                tier,
            },
        });
        open_item = true;
    }
    for entry in &mut items {
        entry.item.content = normalize_content(&entry.item.content);
    }
    Some(items)
}

fn split_id(entry: &str) -> (&str, Option<i64>) {
    let Some((content, rest)) = entry.rsplit_once("<!-- pawchan:id=") else {
        return (entry.trim(), None);
    };
    match rest
        .strip_suffix("-->")
        .and_then(|id| id.trim().parse::<i64>().ok())
    {
        Some(id) => (content.trim(), Some(id)),
        None => (entry.trim(), None),
    }
}

/// One thing that would change in PawChan if the user applies the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HomeChange {
    AddMemory {
        content: String,
        tier: MemoryTier,
        /// PawChan changed the same memory meanwhile, so both are kept.
        conflict: bool,
    },
    EditMemory {
        id: i64,
        before: String,
        after: String,
        tier: MemoryTier,
    },
    MoveMemory {
        id: i64,
        content: String,
        tier: MemoryTier,
    },
    ForgetMemory {
        id: i64,
        content: String,
    },
    EditSoul {
        field: String,
        before: String,
        after: String,
        /// PawChan changed this field meanwhile. Applying replaces that text.
        conflict: bool,
    },
}

/// Compare the file with what PawChan wrote (`baseline`) and what it has now.
/// A memory is only forgotten when PawChan has not touched it since the file
/// was written.
pub(crate) fn plan_memories(
    file: &[FileMemory],
    baseline: &MemoryMap,
    current: &MemoryMap,
) -> Vec<HomeChange> {
    let mut changes = Vec::new();
    let mut seen = HashSet::new();
    let known = |content: &str| current.values().any(|item| item.content == content);
    let mut added: HashSet<&str> = HashSet::new();
    for entry in file {
        let FileMemory { id, item } = entry;
        let mut add = |conflict: bool| {
            if !known(&item.content) && added.insert(&item.content) {
                changes.push(HomeChange::AddMemory {
                    content: item.content.clone(),
                    tier: item.tier,
                    conflict,
                });
            }
        };
        // A copied line keeps the id of its original; only the first counts.
        let Some(id) = id.filter(|id| seen.insert(*id)) else {
            add(false);
            continue;
        };
        let Some(now) = current.get(&id) else {
            // PawChan has forgotten it. Bring it back only if it was edited.
            if baseline
                .get(&id)
                .is_none_or(|base| base.content != item.content)
            {
                add(false);
            }
            continue;
        };
        let base = baseline.get(&id).unwrap_or(now);
        if item.content != base.content && item.content != now.content {
            if now.content != base.content {
                add(true);
                continue;
            }
            changes.push(HomeChange::EditMemory {
                id,
                before: now.content.clone(),
                after: item.content.clone(),
                tier: if item.tier == base.tier {
                    now.tier
                } else {
                    item.tier
                },
            });
        } else if item.tier != base.tier && item.tier != now.tier {
            changes.push(HomeChange::MoveMemory {
                id,
                content: now.content.clone(),
                tier: item.tier,
            });
        }
    }
    for (id, base) in baseline {
        if !seen.contains(id) && current.get(id) == Some(base) {
            changes.push(HomeChange::ForgetMemory {
                id: *id,
                content: base.content.clone(),
            });
        }
    }
    changes
}

pub(crate) fn plan_soul(file: &Soul, baseline: &Soul, current: &Soul) -> Vec<HomeChange> {
    SOUL_FIELDS
        .into_iter()
        .filter_map(|name| {
            let (after, base, before) =
                (file.field(name), baseline.field(name), current.field(name));
            (after != base && after != before).then(|| HomeChange::EditSoul {
                field: name.to_string(),
                before: before.to_string(),
                after: after.to_string(),
                conflict: before != base,
            })
        })
        .collect()
}

// ── notebook/YYYY-MM-DD.md ──────────────────────────────

pub(crate) const DAY: &str = "day";
pub(crate) const NOTE: &str = "note";

pub(crate) fn new_day_file(
    date: &str,
    summary: &str,
    note: &str,
    language: HomeLanguage,
) -> String {
    format!(
        "# {date}\n\n{}\n## {}\n\n{}",
        new_block(DAY, summary),
        language.pick("Our note", "我们的小纸条"),
        new_block(NOTE, &escape_markers(&normalize_newlines(note)))
    )
}

pub(crate) fn set_note(text: &str, note: &str) -> Option<String> {
    replace_block(text, NOTE, &escape_markers(&normalize_newlines(note)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(content: &str, tier: MemoryTier) -> MemoryItem {
        MemoryItem {
            content: content.into(),
            tier,
        }
    }

    fn sample() -> MemoryMap {
        [
            (1, memory("likes cats", MemoryTier::Core)),
            (2, memory("two\n\nparagraphs", MemoryTier::Core)),
            (7, memory("met on Monday", MemoryTier::Ephemeral)),
        ]
        .into()
    }

    #[test]
    fn partner_file_round_trips_without_changes() {
        for language in [HomeLanguage::En, HomeLanguage::Zh] {
            let text = new_partner_file("Paw", &sample(), language);
            let parsed = parse_partner(&text).unwrap();
            assert_eq!(parsed.len(), 3);
            assert_eq!(plan_memories(&parsed, &sample(), &sample()), []);
            // Windows editors may rewrite every line ending.
            let crlf = normalize_newlines(&text.replace('\n', "\r\n"));
            assert_eq!(parse_partner(&crlf).unwrap(), parsed);
        }
        let empty = new_partner_file("Paw", &MemoryMap::new(), HomeLanguage::En);
        assert_eq!(parse_partner(&empty).unwrap(), []);
    }

    #[test]
    fn edits_moves_additions_and_deletions_are_found() {
        let text = new_partner_file("Paw", &sample(), HomeLanguage::En)
            .replace("likes cats", "likes cats and dogs")
            .replace(
                "- met on Monday <!-- pawchan:id=7 -->",
                "* new fact\nplain line",
            )
            .replace("- two", "- two");
        let plan = plan_memories(&parse_partner(&text).unwrap(), &sample(), &sample());
        assert_eq!(
            plan,
            [
                HomeChange::EditMemory {
                    id: 1,
                    before: "likes cats".into(),
                    after: "likes cats and dogs".into(),
                    tier: MemoryTier::Core
                },
                HomeChange::AddMemory {
                    content: "new fact".into(),
                    tier: MemoryTier::Ephemeral,
                    conflict: false
                },
                HomeChange::AddMemory {
                    content: "plain line".into(),
                    tier: MemoryTier::Ephemeral,
                    conflict: false
                },
                HomeChange::ForgetMemory {
                    id: 7,
                    content: "met on Monday".into()
                },
            ]
        );

        let moved = [FileMemory {
            id: Some(7),
            item: memory("met on Monday", MemoryTier::Core),
        }];
        let only: MemoryMap = [(7, memory("met on Monday", MemoryTier::Ephemeral))].into();
        assert_eq!(
            plan_memories(&moved, &only, &only),
            [HomeChange::MoveMemory {
                id: 7,
                content: "met on Monday".into(),
                tier: MemoryTier::Core
            }]
        );
    }

    #[test]
    fn newer_changes_in_the_app_are_never_overwritten() {
        let baseline = sample();
        let mut current = sample();
        current.get_mut(&1).unwrap().content = "likes foxes".into();
        current.remove(&7);
        current.insert(9, memory("brand new", MemoryTier::Core));
        // The user edited 1 and deleted every other line.
        let file = [FileMemory {
            id: Some(1),
            item: memory("likes dogs", MemoryTier::Core),
        }];
        assert_eq!(
            plan_memories(&file, &baseline, &current),
            [
                HomeChange::AddMemory {
                    content: "likes dogs".into(),
                    tier: MemoryTier::Core,
                    conflict: true
                },
                HomeChange::ForgetMemory {
                    id: 2,
                    content: "two\n\nparagraphs".into()
                },
            ]
        );
        // Without a baseline nothing can be told apart, so nothing is deleted.
        assert_eq!(plan_memories(&[], &MemoryMap::new(), &current), []);
        // An unedited line that PawChan has forgotten stays forgotten.
        let stale = [FileMemory {
            id: Some(7),
            item: memory("met on Monday", MemoryTier::Ephemeral),
        }];
        assert!(!plan_memories(&stale, &baseline, &current)
            .iter()
            .any(|change| matches!(change, HomeChange::AddMemory { .. })));
    }

    #[test]
    fn copied_lines_become_new_memories_once() {
        let base: MemoryMap = [(1, memory("a", MemoryTier::Core))].into();
        let entry = |id, content: &str| FileMemory {
            id,
            item: memory(content, MemoryTier::Core),
        };
        let plan = plan_memories(
            &[
                entry(Some(1), "a"),
                entry(Some(1), "b"),
                entry(None, "b"),
                entry(None, "a"),
            ],
            &base,
            &base,
        );
        assert_eq!(
            plan,
            [HomeChange::AddMemory {
                content: "b".into(),
                tier: MemoryTier::Core,
                conflict: false
            }]
        );
    }

    #[test]
    fn damaged_files_are_rejected() {
        let text = new_partner_file("Paw", &sample(), HomeLanguage::En);
        assert!(parse_partner("").is_none());
        assert!(parse_partner(&text.replace("<!-- /pawchan:memories -->", "")).is_none());
        assert!(parse_partner(&text.replace("<!-- pawchan:section=core -->", "")).is_none());
        assert!(parse_partner(&format!("{text}{text}")).is_none());
        assert!(replace_block("nothing here", DAY, "x").is_none());
    }

    #[test]
    fn marker_like_memories_cannot_break_the_file() {
        let nasty: MemoryMap = [(
            3,
            memory(
                "x <!-- /pawchan:memories --> <!-- pawchan:id=1 -->",
                MemoryTier::Core,
            ),
        )]
        .into();
        let parsed = parse_partner(&new_partner_file("Paw", &nasty, HomeLanguage::En)).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, Some(3));
    }

    #[test]
    fn soul_keeps_user_text_and_reports_conflicts() {
        let base = Soul {
            persona: "kind\n\n## Rules\nbe nice".into(),
            nickname: "friend".into(),
            examples: String::new(),
        };
        let text = new_soul_file("Paw", &base, HomeLanguage::Zh);
        assert_eq!(parse_soul(&text).unwrap(), base);
        let mine = format!("{text}\nmy own footer\n");
        let updated = update_soul_file(
            &mine,
            &Soul {
                nickname: "captain".into(),
                ..base.clone()
            },
        )
        .unwrap();
        assert!(updated.ends_with("my own footer\n"));
        assert_eq!(parse_soul(&updated).unwrap().nickname, "captain");

        let mut file = base.clone();
        file.persona = "bold".into();
        file.nickname = "boss".into();
        let mut current = base.clone();
        current.nickname = "captain".into();
        let plan = plan_soul(&file, &base, &current);
        assert!(
            matches!(&plan[0], HomeChange::EditSoul { field, conflict: false, .. } if field == "persona")
        );
        assert!(
            matches!(&plan[1], HomeChange::EditSoul { field, conflict: true, .. } if field == "nickname")
        );
        assert_eq!(plan_soul(&base, &base, &current), []);
    }

    #[test]
    fn day_files_keep_notes_when_the_summary_changes() {
        let text = new_day_file("2026-12-29", "- 1 chat", "hello", HomeLanguage::Zh);
        let updated = replace_block(&text, DAY, "- 2 chats").unwrap();
        assert_eq!(block(&updated, NOTE), Some("hello"));
        let noted = set_note(&updated, "a <!-- /pawchan:note --> b").unwrap();
        assert_eq!(block(&noted, NOTE), Some("a <!-- /pawchan note --> b"));
        assert_eq!(block(&noted, DAY), Some("- 2 chats"));
    }
}
