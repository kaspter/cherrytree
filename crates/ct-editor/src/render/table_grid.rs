//! Pure parsing of the raw table XML snippet (`Table.text`) into a plain
//! text grid. No XML crate: the upstream persisted cells are plain text, so
//! the parser only needs row/cell extraction and standard entity unescaping
//! (spec §4.3). Malformed input degrades to an empty grid instead of panicking.

/// Parsed plain-text grid plus column sizing hints.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grid {
    pub rows: Vec<Vec<String>>,
    /// Per-column fixed width (pt); `None` means auto-size.
    pub col_widths: Vec<Option<f32>>,
    pub col_min: i32,
    pub col_max: i32,
}

/// Parse the `<table …>` snippet into a grid.
#[must_use]
pub fn parse_table(text: &str, col_min: i32, col_max: i32) -> Grid {
    let col_widths = parse_col_widths(text);
    let mut rows = Vec::new();

    for row_chunk in split_blocks(text, "row") {
        let mut cells = Vec::new();
        for cell_chunk in split_blocks(row_chunk, "cell") {
            cells.push(unescape(inner_text(cell_chunk)));
        }
        if cells.is_empty() {
            cells.push(String::new());
        }
        rows.push(cells);
    }

    Grid {
        rows,
        col_widths,
        col_min,
        col_max,
    }
}

fn parse_col_widths(snippet: &str) -> Vec<Option<f32>> {
    let Some(value) = xml_attr(snippet, "col_widths") else {
        return Vec::new();
    };
    value
        .split(',')
        .map(|token| token.trim().parse::<f32>().ok())
        .map(|width| width.map(|w| w.max(1.0)))
        .collect()
}

/// Extract a quoted attribute value from the opening tag of an XML-ish snippet.
fn xml_attr<'a>(snippet: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = snippet.find(&needle)? + needle.len();
    let end = snippet[start..].find('"')? + start;
    Some(&snippet[start..end])
}

/// Split the content between `<tag …>` and `</tag>` blocks.
fn split_blocks<'a>(text: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(open_pos) = rest.find(&open) {
        let after_open = &rest[open_pos..];
        let Some(tag_end) = after_open.find('>') else {
            break;
        };
        let body_start = tag_end + 1;
        let Some(close_pos) = after_open.find(&close) else {
            break;
        };
        blocks.push(&after_open[body_start..close_pos]);
        rest = &after_open[close_pos + close.len()..];
    }
    blocks
}

/// Strip any inner tags from a cell chunk, leaving the visible text.
fn inner_text(chunk: &str) -> String {
    let mut out = String::with_capacity(chunk.len());
    let mut in_tag = false;
    for ch in chunk.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Unescape the five standard XML entities that appear in persisted text.
fn unescape(input: String) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Escape one cell's plain text for the persisted `<cell>` payload.
///
/// Mirrors [`unescape`] on the read path; `'` is not escaped in cell text
/// (attribute-style quoting is not used here).
#[must_use]
pub fn escape_cell(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Serialize a plain-text grid back into the upstream `<table …>` snippet.
///
/// `widths` aligns by column index; `None` entries render as empty tokens so
/// the comma layout stays aligned with the grid. `is_light` writes the
/// `is_light="1"` marker for light tables (spec §4.3; KD-BR-05 keeps
/// `col_min`/`col_max` out of the reversible subset).
#[must_use]
pub fn serialize_table(rows: &[Vec<String>], widths: &[Option<f32>], is_light: bool) -> String {
    let col_count = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let tokens: Vec<String> = (0..col_count)
        .map(|index| match widths.get(index).copied().flatten() {
            Some(width) => format!("{:.0}", width.max(1.0)),
            None => String::new(),
        })
        .collect();
    let has_fixed = tokens.iter().any(|token| !token.is_empty());
    let widths_attr = tokens.join(",");

    let mut out = String::from("<table");
    if has_fixed {
        out.push_str(" col_widths=\"");
        out.push_str(&widths_attr);
        out.push('"');
    }
    if is_light {
        out.push_str(" is_light=\"1\"");
    }
    out.push('>');
    for row in rows {
        out.push_str("<row>");
        for cell in row {
            out.push_str("<cell>");
            out.push_str(&escape_cell(cell));
            out.push_str("</cell>");
        }
        out.push_str("</row>");
    }
    out.push_str("</table>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNIPPET: &str = r#"<table char_offset="49" justification="left" col_min="60" col_max="60" col_widths="105,75">
      <row>
        <cell>йцукенгшщз</cell>
        <cell>2</cell>
      </row>
      <row>
        <cell>3</cell>
        <cell>4</cell>
      </row>
    </table>"#;

    #[test]
    fn parses_rows_and_cells() {
        let grid = parse_table(SNIPPET, 60, 60);
        assert_eq!(grid.rows.len(), 2);
        assert_eq!(grid.rows[0], vec!["йцукенгшщз", "2"]);
        assert_eq!(grid.rows[1], vec!["3", "4"]);
        assert_eq!(grid.col_widths, vec![Some(105.0), Some(75.0)]);
    }

    #[test]
    fn decodes_entities_and_strips_inner_tags() {
        let snippet = r#"<table><row><cell>a &amp; b &lt; c</cell><cell><b>bold</b> text</cell></row></table>"#;
        let grid = parse_table(snippet, 0, 0);
        assert_eq!(grid.rows[0][0], "a & b < c");
        assert_eq!(grid.rows[0][1], "bold text");
    }

    #[test]
    fn malformed_grid_is_empty_not_panicky() {
        let grid = parse_table("not a table", 0, 0);
        assert!(grid.rows.is_empty());
        let grid = parse_table("<table><row><cell>oops", 0, 0);
        assert!(grid.rows.is_empty());
    }

    #[test]
    fn missing_col_widths_falls_back_to_auto() {
        let snippet = r#"<table><row><cell>x</cell></row></table>"#;
        let grid = parse_table(snippet, 40, 80);
        assert!(grid.col_widths.is_empty());
        assert_eq!(grid.col_min, 40);
        assert_eq!(grid.col_max, 80);
    }
}
