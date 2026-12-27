//! Markdown importer (spec §6.3).
//!
//! A hand-written line-oriented scanner: fenced code blocks, ATX headings,
//! headings underlined with `=`/`-`, bullet/ordered lists, tables degraded to
//! plain text, and inline emphasis/links/inline code. Images keep alt text only.

use std::path::Path;

use ct_core::{FontFamily, NodeContent, SpanStyle, TextScale, Weight};

use crate::common::{
    CHARS_LISTBUL, HRULE, RawNode, RichBuilder, Syntax, codebox_anchor, collapse_inline,
    normalize_link, read_utf8,
};
use crate::error::{ImportError, ImportWarning};

/// Import a Markdown file as a single rich-text node named by the file stem.
pub fn import_markdown_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<RawNode, ImportError> {
    let text = read_utf8(path)?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Markdown")
        .to_owned();
    let content = parse_markdown(&text, warnings);
    Ok(RawNode::new(name, Syntax::Rich).with_content(content))
}

/// Parse Markdown body text into [`NodeContent`].
pub fn parse_markdown(text: &str, warnings: &mut Vec<ImportWarning>) -> NodeContent {
    let mut builder = RichBuilder::new();
    let mut lines = text.split('\n').peekable();
    // A plain paragraph line is held back until the next line confirms whether it
    // is a setext underline (`==` H1 / `----` H2, upstream ct_parser_md.cc:134-141).
    let mut pending: Option<String> = None;
    while let Some(line) = lines.next() {
        let line = line.strip_suffix('\r').unwrap_or(line);

        // Fenced code block
        if let Some((fence_char, fence_len, info)) = detect_fence(line) {
            flush_pending(&mut builder, pending.take(), warnings);
            let mut code = String::new();
            let mut closed = false;
            while let Some(next) = lines.peek() {
                let n = next.strip_suffix('\r').unwrap_or(next);
                let t = n.trim_start();
                let close_len = t.chars().take_while(|c| *c == fence_char).count();
                if close_len >= fence_len && close_len == t.chars().count() {
                    closed = true;
                    lines.next();
                    break;
                }
                code.push_str(next);
                code.push('\n');
                lines.next();
            }
            if !closed {
                warnings.push(ImportWarning::new(
                    "unterminated_fence",
                    "Markdown code fence is not closed",
                ));
            }
            let offset = builder.plain_text_len();
            builder.add_anchor(codebox_anchor(offset, code.trim_end_matches('\n'), &info));
            builder.add_newline();
            continue;
        }

        // ATX heading
        if let Some(rest) = line.strip_prefix('#') {
            flush_pending(&mut builder, pending.take(), warnings);
            let level = line.chars().take_while(|c| *c == '#').count().min(6);
            let heading = rest.trim_start_matches('#').trim().to_owned();
            if !heading.is_empty() {
                let scale = match level {
                    1 => Some(TextScale::H1),
                    2 => Some(TextScale::H2),
                    _ => Some(TextScale::H3),
                };
                let style = SpanStyle {
                    scale,
                    ..Default::default()
                };
                parse_inline(&heading, &style, &mut builder, warnings);
                builder.add_newline();
            }
            continue;
        }

        let trimmed = line.trim();

        // A pending plain paragraph may be promoted to a setext heading by this
        // underline line (`==` H1 / `----` H2, upstream ct_parser_md.cc:134-141).
        if let Some(prev) = pending.take() {
            if let Some(scale) = setext_scale(trimmed) {
                let style = SpanStyle {
                    scale: Some(scale),
                    ..Default::default()
                };
                parse_inline(&prev, &style, &mut builder, warnings);
                builder.add_newline();
                continue;
            }
            flush_pending(&mut builder, Some(prev), warnings);
        }

        // Horizontal rule (not a setext underline, see above)
        if is_hrule(trimmed) {
            flush_pending(&mut builder, pending.take(), warnings);
            builder.push_text(HRULE, &SpanStyle::default(), true);
            builder.add_newline();
            continue;
        }

        // Table: consecutive lines containing '|'
        if line.contains('|') {
            flush_pending(&mut builder, pending.take(), warnings);
            let mut rows: Vec<String> = vec![line.to_owned()];
            while let Some(next) = lines.peek().cloned() {
                if !next.contains('|') {
                    break;
                }
                lines.next();
                rows.push(next.trim_end_matches('\r').to_owned());
            }
            let mut first = true;
            for row in rows {
                let cells = row
                    .split('|')
                    .map(collapse_inline)
                    .collect::<Vec<_>>()
                    .join(" | ");
                if !cells.is_empty() {
                    if !first {
                        builder.add_newline();
                    }
                    builder.push_text(&cells, &SpanStyle::default(), false);
                    first = false;
                }
            }
            builder.add_newline();
            continue;
        }

        // Bullet list
        let trimmed_left = line.trim_start();
        let indent = line.len() - trimmed_left.len();
        if let Some(rest) = bullet_item(trimmed_left) {
            flush_pending(&mut builder, pending.take(), warnings);
            let level = (indent / 2).min(CHARS_LISTBUL.len().saturating_sub(1));
            let marker = format!("{} ", CHARS_LISTBUL[level]);
            builder.push_text(&marker, &SpanStyle::default(), false);
            parse_inline(
                rest.trim_start(),
                &SpanStyle::default(),
                &mut builder,
                warnings,
            );
            builder.add_newline();
            continue;
        }

        // Ordered list
        if let Some((number, rest)) = ordered_item(trimmed_left) {
            flush_pending(&mut builder, pending.take(), warnings);
            let marker = format!("{number}. ");
            builder.push_text(&marker, &SpanStyle::default(), false);
            parse_inline(
                rest.trim_start(),
                &SpanStyle::default(),
                &mut builder,
                warnings,
            );
            builder.add_newline();
            continue;
        }

        // Plain paragraph: hold this line back in case the next one is a setext
        // underline (handled at the top of the loop).
        pending = Some(line.to_owned());
    }
    flush_pending(&mut builder, pending.take(), warnings);
    builder.finish()
}

fn flush_pending(
    builder: &mut RichBuilder,
    pending: Option<String>,
    warnings: &mut Vec<ImportWarning>,
) {
    if let Some(line) = pending {
        parse_inline(&line, &SpanStyle::default(), builder, warnings);
        builder.add_newline();
    }
}

/// Horizontal rule: three or more `*` on their own line (upstream `***\n`,
/// ct_parser_md.cc:151-155). A run of `-`/`_` is a setext underline or plain text,
/// not a divider.
fn is_hrule(trimmed: &str) -> bool {
    trimmed.len() >= 3 && trimmed.chars().all(|c| c == '*')
}

/// Setext underline scale: `==` (2+) → H1, `----` (4+) → H2 (upstream ct_parser_md.cc:134-141).
fn setext_scale(trimmed: &str) -> Option<TextScale> {
    if trimmed.chars().all(|c| c == '=') && trimmed.len() >= 2 {
        Some(TextScale::H1)
    } else if trimmed.chars().all(|c| c == '-') && trimmed.len() >= 4 {
        Some(TextScale::H2)
    } else {
        None
    }
}

fn detect_fence(line: &str) -> Option<(char, usize, String)> {
    let t = line.trim_start();
    let fence_char = t.chars().next()?;
    if fence_char != '`' && fence_char != '~' {
        return None;
    }
    let fence_len = t.chars().take_while(|c| *c == fence_char).count();
    // A code fence needs at least three fence characters; two tildes/bacticks
    // are inline strikethrough/code rather than a fence.
    if fence_len < 3 {
        return None;
    }
    let info = t[fence_len..].trim().to_owned();
    Some((fence_char, fence_len, info))
}

fn bullet_item(line: &str) -> Option<&str> {
    let first = line.chars().next()?;
    if first == '-' || first == '*' || first == '+' {
        Some(line[1..].strip_prefix(' ').unwrap_or(&line[1..]))
    } else {
        None
    }
}

fn ordered_item(line: &str) -> Option<(usize, &str)> {
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 9 {
        return None;
    }
    let number: usize = line[..digits].parse().ok()?;
    let rest = &line[digits..];
    let rest = rest.strip_prefix('.').or_else(|| rest.strip_prefix(")"))?;
    Some((number, rest))
}

/// Inline markup: bold/italic/strike/mono/links/autolinks/images.
fn parse_inline(
    line: &str,
    base: &SpanStyle,
    builder: &mut RichBuilder,
    warnings: &mut Vec<ImportWarning>,
) {
    let mut pos = 0;
    let chars: Vec<char> = line.chars().collect();
    while pos < chars.len() {
        let rest: String = chars[pos..].iter().collect();

        // Code span
        if let Some(close) = rest.find('`') {
            let candidate = &rest[..close];
            if !candidate.contains('`') {
                let mut style = base.clone();
                style.family = Some(FontFamily::Monospace);
                builder.push_text(candidate, &style, true);
                pos += close + 1;
                continue;
            }
        }

        // Image: ![alt](uri)
        if let Some(img) = rest.strip_prefix("![")
            && let Some(bracket) = img.find(']')
        {
            let alt = &img[..bracket];
            let after = &img[bracket + 1..];
            if let Some(paren) = after.find('(') {
                let rest2 = &after[paren + 1..];
                let end = rest2.find(')').unwrap_or(rest2.len());
                warnings.push(ImportWarning::new(
                    "image_dropped",
                    format!("embedded image '{alt}' is not decoded (KD-IM-01)"),
                ));
                builder.push_text(alt, base, false);
                pos += 6 + bracket + paren + end;
            } else {
                pos += bracket + 2;
            }
            continue;
        }

        // Link: [text](url)
        if let Some(link) = rest.strip_prefix('[')
            && let Some(bracket) = link.find(']')
        {
            let text = &link[..bracket];
            let after = &link[bracket + 1..];
            if let Some(paren) = after.find('(') {
                let rest2 = &after[paren + 1..];
                let end = rest2.find(')').unwrap_or(rest2.len());
                let url = rest2[..end].trim();
                let mut style = base.clone();
                style.link = Some(normalize_link(url));
                builder.push_text(text, &style, false);
                pos += 4 + bracket + paren + end;
            }
            continue;
        }

        // Delimiter emphasis: *** / ___ / ** / __ / ~~ / * / _
        if let Some((del, style, closing)) = match_delimiter(&rest, base)
            && let Some(close) = rest[del.len()..].find(closing)
        {
            let inner = &rest[del.len()..del.len() + close];
            builder.push_text(inner, &style, false);
            pos += del.len() + close + closing.len();
            continue;
        }

        // Autolink <http://...>
        if let Some(end) = rest.find('>') {
            let candidate = &rest[1..end];
            if candidate.starts_with("http://") || candidate.starts_with("https://") {
                let mut style = base.clone();
                style.link = Some(normalize_link(candidate));
                builder.push_text(candidate, &style, false);
                pos += end + 1;
                continue;
            }
        }

        // Plain char
        builder.push_text(&chars[pos].to_string(), base, false);
        pos += 1;
    }
}

fn match_delimiter<'a>(rest: &'a str, base: &SpanStyle) -> Option<(&'a str, SpanStyle, &'a str)> {
    let mut style = base.clone();
    if let Some(inner) = rest.strip_prefix("***") {
        let _ = inner;
        style.weight = Some(Weight::Heavy);
        style.italic = true;
        Some(("***", style, "***"))
    } else if let Some(inner) = rest.strip_prefix("___") {
        let _ = inner;
        style.weight = Some(Weight::Heavy);
        Some(("___", style, "___"))
    } else if let Some(inner) = rest.strip_prefix("**") {
        let _ = inner;
        style.weight = Some(Weight::Heavy);
        Some(("**", style, "**"))
    } else if let Some(inner) = rest.strip_prefix("__") {
        let _ = inner;
        style.weight = Some(Weight::Heavy);
        Some(("__", style, "__"))
    } else if let Some(inner) = rest.strip_prefix("~~") {
        let _ = inner;
        style.strikethrough = true;
        Some(("~~", style, "~~"))
    } else if let Some(inner) = rest.strip_prefix('*') {
        let _ = inner;
        style.italic = true;
        Some(("*", style, "*"))
    } else if let Some(inner) = rest.strip_prefix('_') {
        let _ = inner;
        style.italic = true;
        Some(("_", style, "_"))
    } else {
        None
    }
}
