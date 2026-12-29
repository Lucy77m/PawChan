// pattern: Functional Core
//! Quota and balance reports pushed by harness adapters (for example the
//! DeepSeek Harness plugin's account balance subscription), aggregated with a
//! short expiry so the pet window never shows unbounded stale numbers.
use crate::harness::protocol::{truncate_chars, HarnessKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const QUOTA_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_PROVIDER_CHARS: usize = 64;
const MAX_UNIT_CHARS: usize = 24;
const MAX_LABEL_CHARS: usize = 80;
const MAX_MODEL_CHARS: usize = 96;
const MAX_RESET_CHARS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum QuotaKind {
    /// A usage allowance such as tokens, requests or credits remaining.
    Quota,
    /// An account balance in a currency/credit unit.
    Balance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HarnessQuotaReport {
    pub harness: HarnessKind,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model_name: Option<String>,
    pub kind: QuotaKind,
    pub remaining: f64,
    #[serde(default)]
    pub limit: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub resets_at: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HarnessQuotaSnapshot {
    pub harness: HarnessKind,
    pub provider: String,
    #[serde(default)]
    pub model_name: Option<String>,
    pub kind: QuotaKind,
    pub remaining: f64,
    #[serde(default)]
    pub limit: Option<f64>,
    pub unit: String,
    #[serde(default)]
    pub resets_at: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    pub updated_at: String,
}

fn clean_optional(value: Option<String>, max_chars: usize) -> Option<String> {
    value
        .map(|text| truncate_chars(&text, max_chars))
        .filter(|text| !text.is_empty())
}

impl HarnessQuotaReport {
    pub fn normalize(self) -> Result<HarnessQuotaSnapshot, String> {
        if !self.remaining.is_finite() {
            return Err("remaining must be a finite number".into());
        }
        if self.remaining < 0.0 {
            return Err("remaining cannot be negative".into());
        }
        if let Some(limit) = self.limit {
            if !limit.is_finite() || limit <= 0.0 {
                return Err("limit must be a finite positive number".into());
            }
        }
        let provider = truncate_chars(&self.provider, MAX_PROVIDER_CHARS);
        let provider = if provider.is_empty() {
            self.harness.as_str().to_string()
        } else {
            provider
        };
        let unit = truncate_chars(&self.unit, MAX_UNIT_CHARS);
        let unit = if unit.is_empty() {
            match self.kind {
                QuotaKind::Balance => "credits".to_string(),
                QuotaKind::Quota => "quota".to_string(),
            }
        } else {
            unit
        };
        let resets_at = clean_optional(self.resets_at, MAX_RESET_CHARS);
        let label = clean_optional(self.label, MAX_LABEL_CHARS);
        let model_name = clean_optional(self.model_name, MAX_MODEL_CHARS);
        let updated_at = clean_optional(self.updated_at, MAX_RESET_CHARS)
            .filter(|value| chrono::DateTime::parse_from_rfc3339(value).is_ok())
            .unwrap_or_else(|| {
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            });
        Ok(HarnessQuotaSnapshot {
            harness: self.harness,
            provider,
            model_name,
            kind: self.kind,
            remaining: self.remaining,
            limit: self.limit,
            unit,
            resets_at,
            label,
            updated_at,
        })
    }
}

struct StoredQuota {
    snapshot: HarnessQuotaSnapshot,
    received_at: Instant,
}

#[derive(Default)]
pub struct QuotaStore {
    entries: HashMap<(HarnessKind, String), StoredQuota>,
}

impl QuotaStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a report, replacing any earlier value for the same
    /// `(harness, provider)` pair.
    pub fn record(
        &mut self,
        report: HarnessQuotaReport,
        now: Instant,
    ) -> Result<HarnessQuotaSnapshot, String> {
        let snapshot = report.normalize()?;
        self.entries.insert(
            (snapshot.harness, snapshot.provider.clone()),
            StoredQuota {
                snapshot: snapshot.clone(),
                received_at: now,
            },
        );
        Ok(snapshot)
    }

    pub fn list(&mut self, now: Instant) -> Vec<HarnessQuotaSnapshot> {
        self.entries.retain(|_, stored| {
            now.saturating_duration_since(stored.received_at) < QUOTA_TTL
        });
        let mut items: Vec<_> = self
            .entries
            .values()
            .map(|stored| stored.snapshot.clone())
            .collect();
        items.sort_by(|left, right| {
            right
                .updated_at
                .cmp(&left.updated_at)
                .then_with(|| left.provider.cmp(&right.provider))
                .then_with(|| left.harness.as_str().cmp(right.harness.as_str()))
        });
        items
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(harness: HarnessKind, provider: &str, remaining: f64) -> HarnessQuotaReport {
        HarnessQuotaReport {
            harness,
            provider: provider.into(),
            model_name: None,
            kind: QuotaKind::Quota,
            remaining,
            limit: Some(100.0),
            unit: "requests".into(),
            resets_at: None,
            label: None,
            updated_at: Some("2026-12-29T09:00:00.000Z".into()),
        }
    }

    #[test]
    fn normalizes_defaults_and_truncates_free_text() {
        let snapshot = HarnessQuotaReport {
            harness: HarnessKind::DeepseekHarness,
            provider: "   ".into(),
            model_name: Some("d".repeat(MAX_MODEL_CHARS + 8)),
            kind: QuotaKind::Balance,
            remaining: 12.5,
            limit: None,
            unit: String::new(),
            resets_at: Some("".into()),
            label: Some("l".repeat(MAX_LABEL_CHARS + 8)),
            updated_at: Some("not a timestamp".into()),
        }
        .normalize()
        .unwrap();
        assert_eq!(snapshot.provider, "deepseek-harness");
        assert_eq!(snapshot.unit, "credits");
        assert_eq!(snapshot.model_name.unwrap().chars().count(), MAX_MODEL_CHARS + 1);
        assert_eq!(snapshot.label.unwrap().chars().count(), MAX_LABEL_CHARS + 1);
        assert!(chrono::DateTime::parse_from_rfc3339(&snapshot.updated_at).is_ok());
    }

    #[test]
    fn rejects_invalid_numbers() {
        assert!(HarnessQuotaReport {
            remaining: f64::NAN,
            ..report(HarnessKind::Codex, "openai", 1.0)
        }
        .normalize()
        .is_err());
        assert!(HarnessQuotaReport {
            remaining: -1.0,
            ..report(HarnessKind::Codex, "openai", 1.0)
        }
        .normalize()
        .is_err());
        assert!(HarnessQuotaReport {
            limit: Some(0.0),
            ..report(HarnessKind::Codex, "openai", 1.0)
        }
        .normalize()
        .is_err());
    }

    #[test]
    fn replaces_same_provider_and_expires_stale_entries() {
        let now = Instant::now();
        let mut store = QuotaStore::new();
        store.record(report(HarnessKind::DeepseekHarness, "deepseek", 80.0), now).unwrap();
        store.record(report(HarnessKind::DeepseekHarness, "deepseek", 65.0), now).unwrap();
        store.record(report(HarnessKind::ClaudeCode, "anthropic", 10.0), now).unwrap();
        assert_eq!(store.len(), 2);

        let listed = store.list(now);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().any(|entry| entry.remaining == 65.0));

        let expired = store.list(now + QUOTA_TTL + Duration::from_secs(1));
        assert!(expired.is_empty());
        assert_eq!(store.len(), 0);
    }
}
