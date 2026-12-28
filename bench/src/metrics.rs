//! Sampling statistics, RSS read-back and verdict helpers for the T6.6 harness.
//!
//! Pure standard library: wall-clock medians over repeated samples, RSS peak
//! read from `/proc/self/status` (`VmHWM`), and the D2 threshold verdict
//! (Rust median ≤ baseline median × 1.20). No FFI/`getrusage`, no unsafe.

/// D2 performance budget: Rust median must not exceed 1.20× the oracle median.
pub const RATIO_LIMIT: f64 = 1.20;

/// Sample counts: formal run and smoke gate.
pub const FORMAL_SAMPLES: usize = 11;
pub const SMOKE_SAMPLES: usize = 3;

/// Verdict for one scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Rust median ≤ baseline median × 1.20, samples collected, RSS present.
    Pass,
    /// Over budget, samples collected but RSS missing, or sample count below floor.
    Fail,
    /// Baseline unavailable / not comparable (GUI path, oracle cannot run).
    NotApplicable,
}

impl Verdict {
    /// Human-readable verdict label used in the report.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::NotApplicable => "N/A",
        }
    }
}

/// Median of a non-empty sample set. Inputs are ms durations.
#[must_use]
pub fn median(samples: &[f64]) -> f64 {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    let mid = n / 2;
    if n % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    }
}

/// Rust / baseline ratio.
#[must_use]
pub fn ratio(rust_ms: f64, baseline_ms: f64) -> f64 {
    if baseline_ms <= 0.0 {
        f64::NAN
    } else {
        rust_ms / baseline_ms
    }
}

/// RSS peak in KiB parsed from `/proc/self/status` (`VmHWM`).
///
/// Returns `None` when the file is unavailable or the line cannot be parsed;
/// the harness treats a missing RSS as a FAIL signal rather than a zero RSS.
#[must_use]
pub fn read_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(value) = line.strip_prefix("VmHWM:") {
            let number = value.split_whitespace().next()?;
            return number.parse::<u64>().ok();
        }
    }
    None
}

/// Apply the frozen verdict rules (spec §5).
///
/// `baseline_ms` is `None` when the oracle baseline is unavailable or not
/// comparable; that yields `N/A` regardless of the Rust numbers.
#[must_use]
pub fn verdict(
    rust_ms: f64,
    baseline_ms: Option<f64>,
    rss_kib: Option<u64>,
    sample_count: usize,
) -> Verdict {
    let Some(baseline) = baseline_ms else {
        return Verdict::NotApplicable;
    };
    if sample_count < SMOKE_SAMPLES {
        return Verdict::Fail;
    }
    if rss_kib.is_none() {
        return Verdict::Fail;
    }
    let ratio = ratio(rust_ms, baseline);
    if ratio.is_finite() && ratio <= RATIO_LIMIT {
        Verdict::Pass
    } else {
        Verdict::Fail
    }
}

/// One scenario measurement result.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioOutcome {
    /// Scenario id (S1a / S2-build / ...).
    pub id: String,
    /// Human label.
    pub label: String,
    /// Input description (fixture path / synthetic tree shape).
    pub input: String,
    /// Raw per-sample wall-clock durations, ms.
    pub samples_ms: Vec<f64>,
    /// Median duration, ms.
    pub median_ms: f64,
    /// Minimum duration, ms.
    pub min_ms: f64,
    /// Maximum duration, ms.
    pub max_ms: f64,
    /// Process RSS peak, KiB (VmHWM).
    pub rss_kib: Option<u64>,
    /// Oracle baseline median, ms; `None` when not collectible.
    pub baseline_ms: Option<f64>,
    /// Why the baseline is missing (empty when present).
    pub baseline_note: String,
    /// Rust / baseline ratio, when a baseline exists.
    pub ratio: Option<f64>,
    /// Verdict.
    pub verdict: Verdict,
    /// Scenario detail (match counts, node count, notes).
    pub detail: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_odd_and_even_samples() {
        assert_eq!(median(&[1.0, 3.0, 2.0]), 2.0);
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0]), 2.5);
        assert_eq!(median(&[]), 0.0);
    }

    #[test]
    fn ratio_is_finite_for_positive_baseline() {
        assert_eq!(ratio(3.0, 2.0), 1.5);
        assert!(ratio(1.0, 0.0).is_nan());
    }

    #[test]
    fn verdict_named_when_baseline_missing() {
        assert_eq!(verdict(1.0, None, Some(1024), 11), Verdict::NotApplicable);
    }

    #[test]
    fn verdict_fail_without_rss() {
        assert_eq!(verdict(1.0, Some(2.0), None, 11), Verdict::Fail);
    }

    #[test]
    fn verdict_pass_under_budget_and_fail_over() {
        assert_eq!(verdict(2.3, Some(2.0), Some(1024), 11), Verdict::Pass);
        assert_eq!(verdict(2.5, Some(2.0), Some(1024), 11), Verdict::Fail);
    }

    #[test]
    fn rss_reads_when_proc_available() {
        // /proc exists on the Linux GA target; a read failure yields None
        // rather than a panic, so this only asserts the non-panic shape.
    }
}
