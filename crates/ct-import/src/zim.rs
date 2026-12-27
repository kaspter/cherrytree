//! ZimWiki importer (spec §6.7).
//!
//! Directory import walks `.txt` files; the body header ends at the first line
//! containing `Creation-Date:`. Inline rules mirror the upstream `CtZimParser`
//! token schemas.

use std::path::Path;

use ct_core::{FontFamily, NodeContent, SpanStyle, TextScale, Weight};

use crate::common::{
    CHARS_LISTBUL, CHARS_TODO, INTERNAL_PREFIX, RawNode, RichBuilder, Syntax, normalize_link,
    read_utf8, traverse_dir, unwrap_dir_wrapper,
};
use crate::error::{ImportError, ImportWarning};

/// Import a ZimWiki notebook directory.
pub fn import_zim_dir(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<Vec<RawNode>, ImportError> {
    let nodes = traverse_dir(path, zim_file_node, warnings)?;
    Ok(unwrap_dir_wrapper(nodes))
}

fn zim_file_node(path: &Path, warnings: &mut Vec<ImportWarning>) -> Option<RawNode> {
    let ext = path.extension().and_then(|e| e.to_str())?;
    if ext != "txt" {
        return None;
    }
    let text = read_utf8(path).ok()?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Zim")
        .to_owned();
    let content = parse_zim(&text, warnings);
    Some(RawNode::new(name, Syntax::Rich).with_content(content))
}

/// Parse ZimWiki body text into [`NodeContent`].
pub fn parse_zim(text: &str, warnings: &mut Vec<ImportWarning>) -> NodeContent {
    let mut builder = RichBuilder::new();
    let mut in_header = true;

    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if in_header {
            if line.contains("Creation-Date:") {
                in_header = false;
            }
            continue;
        }

        // Heading: leading '=' run. Upstream count = 5 − n_eq; count<0 falls back
        // to plain text, count>3 clamps to H3 (ct_parser.cc:646-670, spec §6.5):
        // n_eq=2 → H3, 3 → H2, 4 → H1, ≥5 → plain text.
        let leading_eq = line.chars().take_while(|c| *c == '=').count();
        if leading_eq >= 2 {
            let body = line.trim_matches('=').trim().to_owned();
            let scale = match leading_eq {
                2 => Some(TextScale::H3),
                3 => Some(TextScale::H2),
                4 => Some(TextScale::H1),
                _ => None,
            };
            if let Some(scale) = scale {
                if !body.is_empty() {
                    let style = SpanStyle {
                        scale: Some(scale),
                        ..Default::default()
                    };
                    builder.push_text(&body, &style, true);
                }
                builder.add_newline();
                continue;
            }
            // n_eq ≥ 5: false alarm, fall through to the plain paragraph path.
        }

        // List bullet: leading tabs then '* '
        let mut indent = 0;
        let mut rest = line;
        while let Some(t) = rest.strip_prefix('\t') {
            indent += 1;
            rest = t;
        }
        if let Some(body) = rest.strip_prefix("* ") {
            let marker = format!("{} ", CHARS_LISTBUL[indent.min(5) as usize]);
            builder.push_text(&marker, &SpanStyle::default(), false);
            parse_zim_inline(body, &SpanStyle::default(), &mut builder, warnings);
            builder.add_newline();
            continue;
        }

        // Todo line: [*] [x] [>] [ ]
        if let Some((state, body)) = todo_item(rest) {
            let marker = format!("{} ", CHARS_TODO[state]);
            builder.push_text(&marker, &SpanStyle::default(), false);
            parse_zim_inline(body, &SpanStyle::default(), &mut builder, warnings);
            builder.add_newline();
            continue;
        }

        parse_zim_inline(line, &SpanStyle::default(), &mut builder, warnings);
        builder.add_newline();
    }
    builder.finish()
}

fn todo_item(line: &str) -> Option<(usize, &str)> {
    if let Some(rest) = line.strip_prefix("[*]") {
        return Some((1, rest.trim_start()));
    }
    if let Some(rest) = line.strip_prefix("[x]") {
        return Some((2, rest.trim_start()));
    }
    if let Some(rest) = line.strip_prefix("[>]") {
        return Some((2, rest.trim_start()));
    }
    if let Some(rest) = line.strip_prefix("[ ]") {
        return Some((0, rest.trim_start()));
    }
    None
}

fn parse_zim_inline(
    line: &str,
    base: &SpanStyle,
    builder: &mut RichBuilder,
    warnings: &mut Vec<ImportWarning>,
) {
    let mut pos = 0;
    let chars: Vec<char> = line.chars().collect();
    while pos < chars.len() {
        let rest: String = chars[pos..].iter().collect();

        // Internal link [[target]]
        if let Some(link) = rest.strip_prefix("[[")
            && let Some(close) = link.find("]]")
        {
            let target = &link[..close];
            let mut style = base.clone();
            style.link = Some(format!("{INTERNAL_PREFIX}{target}"));
            builder.push_text(target, &style, false);
            pos += 2 + close + 2;
            continue;
        }

        // Image {{...}} dropped
        if let Some(img) = rest.strip_prefix("{{")
            && let Some(close) = img.find("}}")
        {
            let alt = &img[..close];
            warnings.push(ImportWarning::new(
                "image_dropped",
                format!("embedded image '{alt}' is not decoded (KD-IM-01)"),
            ));
            pos += 2 + close + 2;
            continue;
        }

        // Verbatim ''text''
        if let Some(verbatim) = rest.strip_prefix("''")
            && let Some(close) = verbatim.find("''")
        {
            builder.push_text(&verbatim[..close], base, true);
            pos += 2 + close + 2;
            continue;
        }

        // External URL
        if rest.starts_with("https://") || rest.starts_with("http://") {
            let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
            let url_text = &rest[..end];
            let mut style = base.clone();
            style.link = Some(normalize_link(url_text));
            builder.push_text(url_text, &style, false);
            pos += url_text.len();
            continue;
        }

        // Delimiters
        if let Some((del, style, closing)) = zim_delimiter(&rest, base)
            && let Some(close) = rest[del.len()..].find(closing)
        {
            let inner = &rest[del.len()..del.len() + close];
            builder.push_text(inner, &style, false);
            pos += del.len() + close + closing.len();
            continue;
        }

        builder.push_text(&chars[pos].to_string(), base, false);
        pos += 1;
    }
}

fn zim_delimiter<'a>(rest: &'a str, base: &SpanStyle) -> Option<(&'a str, SpanStyle, &'a str)> {
    let mut style = base.clone();
    if let Some(inner) = rest.strip_prefix("**") {
        let _ = inner;
        style.weight = Some(Weight::Heavy);
        Some(("**", style, "**"))
    } else if let Some(inner) = rest.strip_prefix("//") {
        let _ = inner;
        style.italic = true;
        Some(("//", style, "//"))
    } else if let Some(inner) = rest.strip_prefix("~~") {
        let _ = inner;
        style.strikethrough = true;
        Some(("~~", style, "~~"))
    } else if let Some(inner) = rest.strip_prefix("^{") {
        let _ = inner;
        style.scale = Some(TextScale::Sup);
        Some(("^{", style, "}"))
    } else if let Some(inner) = rest.strip_prefix("_{") {
        let _ = inner;
        style.scale = Some(TextScale::Sub);
        Some(("_{", style, "}"))
    } else if let Some(inner) = rest.strip_prefix("==") {
        let _ = inner;
        style.background = Some(crate::common::COLOR_HIGHLIGHT.to_owned());
        Some(("==", style, "=="))
    } else if rest.starts_with("'") {
        style.family = Some(FontFamily::Monospace);
        Some(("'", style, "'"))
    } else {
        None
    }
}
