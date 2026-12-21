//! Metric-name linting for the estate naming convention.
//!
//! [`lint_metric_name`] enforces the naming rules every WyattAu service is
//! expected to follow before its metrics reach VictoriaMetrics:
//!
//! - lowercase `snake_case`, starting with a letter;
//! - no leading or trailing underscore;
//! - base units only (`_seconds`, `_bytes`, ratios) — never `_ms`, `_kb`,
//!   `_percent` and friends;
//! - no suffixes reserved for histogram exposition (`_bucket`, `_count`,
//!   `_sum`);
//! - no instrument type embedded in the name (`_gauge`, `_counter`, ...).
//!
//! [`Registry::lint`](crate::Registry::lint) applies the same rules to every
//! registered family, so a bad name fails in CI or at startup instead of
//! silently polluting the time-series database.

use std::fmt;

/// Maximum accepted metric-name length (same cap as UTF-8 names).
pub const MAX_METRIC_NAME_LEN: usize = 128;

/// Suffixes that encode a non-base unit. Prometheus convention is base
/// units: seconds, bytes, and ratios in `[0, 1]`.
const NON_BASE_UNIT_SUFFIXES: &[&str] = &[
    "_ms",
    "_us",
    "_ns",
    "_milliseconds",
    "_microseconds",
    "_nanoseconds",
    "_kb",
    "_mb",
    "_gb",
    "_kilobytes",
    "_megabytes",
    "_gigabytes",
    "_percent",
    "_pct",
];

/// Suffixes reserved for the exposition of histogram internals.
const RESERVED_SUFFIXES: &[&str] = &["_bucket", "_count", "_sum"];

/// Instrument type names, which belong in the metric's kind, not its name.
const TYPE_SUFFIXES: &[&str] = &["_counter", "_gauge", "_histogram", "_summary"];

/// A naming rule enforced by [`lint_metric_name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LintRule {
    /// The name is empty.
    Empty,
    /// The name exceeds [`MAX_METRIC_NAME_LEN`].
    TooLong,
    /// The name is not lowercase `snake_case` starting with a letter.
    NotSnakeCase,
    /// The name starts or ends with an underscore.
    LeadingOrTrailingUnderscore,
    /// The name encodes a non-base unit (milliseconds, kilobytes, percent).
    NonBaseUnitSuffix,
    /// The name ends in a suffix reserved for histogram exposition.
    ReservedSuffix,
    /// The name embeds an instrument type.
    TypeInName,
}

impl fmt::Display for LintRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Empty => "name is empty",
            Self::TooLong => "name is too long",
            Self::NotSnakeCase => "name must be lowercase snake_case starting with a letter",
            Self::LeadingOrTrailingUnderscore => "name must not start or end with an underscore",
            Self::NonBaseUnitSuffix => {
                "name encodes a non-base unit; use seconds, bytes, or a ratio"
            }
            Self::ReservedSuffix => "name ends in a suffix reserved for histogram exposition",
            Self::TypeInName => "name embeds an instrument type",
        };
        f.write_str(text)
    }
}

/// One metric name that failed one naming rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintViolation {
    /// The rejected metric name.
    pub name: String,
    /// The first rule the name failed.
    pub rule: LintRule,
}

impl fmt::Display for LintViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "metric name {:?}: {}", self.name, self.rule)
    }
}

impl std::error::Error for LintViolation {}

/// Checks `name` against the estate naming rules.
///
/// # Errors
///
/// Returns the first [`LintViolation`] when the name breaks a rule.
pub fn lint_metric_name(name: &str) -> Result<(), LintViolation> {
    match first_violation(name) {
        Some(rule) => Err(LintViolation {
            name: name.to_string(),
            rule,
        }),
        None => Ok(()),
    }
}

fn first_violation(name: &str) -> Option<LintRule> {
    if name.is_empty() {
        return Some(LintRule::Empty);
    }
    if name.len() > MAX_METRIC_NAME_LEN {
        return Some(LintRule::TooLong);
    }
    if name.starts_with('_') || name.ends_with('_') {
        return Some(LintRule::LeadingOrTrailingUnderscore);
    }
    let first_is_letter = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase());
    let all_snake = name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !first_is_letter || !all_snake {
        return Some(LintRule::NotSnakeCase);
    }
    if NON_BASE_UNIT_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return Some(LintRule::NonBaseUnitSuffix);
    }
    if RESERVED_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return Some(LintRule::ReservedSuffix);
    }
    if TYPE_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return Some(LintRule::TypeInName);
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::Registry;

    #[test]
    fn accepts_canonical_names() {
        for name in [
            "http_requests_total",
            "node_cpu_seconds_total",
            "process_resident_memory_bytes",
            "build_info",
            "http_request_duration_seconds",
        ] {
            lint_metric_name(name).unwrap();
        }
    }

    #[test]
    fn rejects_malformed_names() {
        assert_eq!(lint_metric_name("").unwrap_err().rule, LintRule::Empty);
        assert_eq!(
            lint_metric_name("HttpRequests").unwrap_err().rule,
            LintRule::NotSnakeCase
        );
        assert_eq!(
            lint_metric_name("_leading").unwrap_err().rule,
            LintRule::LeadingOrTrailingUnderscore
        );
        assert_eq!(
            lint_metric_name("9lives").unwrap_err().rule,
            LintRule::NotSnakeCase
        );
    }

    #[test]
    fn rejects_non_base_units() {
        for name in ["latency_ms", "size_kb", "cpu_percent", "age_milliseconds"] {
            assert_eq!(
                lint_metric_name(name).unwrap_err().rule,
                LintRule::NonBaseUnitSuffix,
                "{name}"
            );
        }
    }

    #[test]
    fn rejects_reserved_and_type_suffixes() {
        assert_eq!(
            lint_metric_name("requests_count").unwrap_err().rule,
            LintRule::ReservedSuffix
        );
        assert_eq!(
            lint_metric_name("queue_gauge").unwrap_err().rule,
            LintRule::TypeInName
        );
    }

    #[test]
    fn registry_lint_reports_every_bad_name() {
        let r = Registry::new();
        let _ok = r.counter("requests_total", "Fine.", &[]).unwrap();
        let _bad = r.counter("latency_ms", "Wrong unit.", &[]).unwrap();
        let violations = r.lint().unwrap();
        assert_eq!(violations.len(), 1);
        let violation = violations.first().expect("one violation");
        assert_eq!(violation.name, "latency_ms");
        assert_eq!(violation.rule, LintRule::NonBaseUnitSuffix);
    }

    #[test]
    fn clean_registry_lints_empty() {
        let r = Registry::new();
        let _ = r.gauge("queue_depth", "Depth.", &[]).unwrap();
        assert!(r.lint().unwrap().is_empty());
    }
}
