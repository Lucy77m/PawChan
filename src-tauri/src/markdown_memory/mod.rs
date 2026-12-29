// pattern: Functional Core (module root)
//! The companion's home folder: human-readable, Git-friendly Markdown.
//!
//! `companion-home/<character>/soul.md` mirrors who the character is,
//! `PARTNER.md` mirrors what it remembers, and `notebook/YYYY-MM-DD.md` holds
//! the days spent together. SQLite stays the source of truth. Edits made in
//! the files only take effect after the user has seen and applied them.
pub mod document;
pub mod home;
pub mod journal;

pub use home::{CompanionHome, CompanionHomeConfig};
