//! Paging and restricted-layout constants (spec `multi-node-edit.md` §8).

/// Sections per page (upstream: 25).
pub const PAGE_SIZE: usize = 25;

/// Per-section scroller height cap in restricted mode (px).
pub const SECTION_MAX_HEIGHT_PX: usize = 600;

/// Estimated page height above which restricted layout kicks in (px).
pub const SAFE_PAGE_HEIGHT_PX: usize = 30_000;

/// Line height used for section height estimation (px). OBS-02: re-check the
/// local line height against Xvfb measurement before locking the constant.
const LINE_HEIGHT_PX: usize = 24;

/// Minimum expanded section height for a small page (px).
const MIN_SECTION_HEIGHT_PX: usize = 80;

/// Estimate one section's natural height from its line count.
#[must_use]
pub fn estimate_section_height(line_count: usize) -> usize {
    let body = line_count.saturating_mul(LINE_HEIGHT_PX);
    body.saturating_add(LINE_HEIGHT_PX)
        .max(MIN_SECTION_HEIGHT_PX)
}

/// Estimate the combined natural height of a page from per-section heights.
#[must_use]
pub fn estimate_page_height(section_heights: &[usize]) -> usize {
    section_heights.iter().copied().sum()
}

/// Whether restricted layout applies: more than one page of sections, or the
/// estimated page height exceeds the safe budget.
#[must_use]
pub fn is_restricted(section_count: usize, estimated_page_height: usize) -> bool {
    section_count > PAGE_SIZE || estimated_page_height > SAFE_PAGE_HEIGHT_PX
}

/// Total page count for a selection of `total` sections.
#[must_use]
pub fn page_count(total: usize) -> usize {
    total.div_ceil(PAGE_SIZE)
}

/// Clamp a requested page start index into the valid range for `total`.
#[must_use]
pub fn clamp_page_start(start: usize, total: usize) -> usize {
    if total == 0 {
        return 0;
    }
    let max = total.saturating_sub(1);
    start.min(max)
}

/// Page label shown beside Prev/Next (spec §8):
/// `Showing selected nodes <start>-<end> of <total>`.
#[must_use]
pub fn page_label(start: usize, end: usize, total: usize) -> String {
    format!("Showing selected nodes {start}-{end} of {total}")
}
