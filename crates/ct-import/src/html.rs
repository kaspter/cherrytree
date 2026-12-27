//! Hand-written HTML tokenizer and SAX-style parser, shared by the HTML,
//! KeepNote, RedNotebook and NoteCase importers (spec §6.1).
//!
//! The parser mirrors the upstream `CtHtml2Xml` state machine: whitespace
//! collapse, style frame stack, list state, degraded tables and dropped images.

use std::path::Path;

use ct_core::{FontFamily, Justification, NodeContent, SpanStyle, TextScale, Weight};

use crate::common::{
    CHARS_LISTBUL, RawNode, RichBuilder, Syntax, collapse_inline, normalize_link, read_utf8,
};
use crate::error::{ImportError, ImportWarning};

/// Import an HTML file as a single rich-text node named by the file stem.
pub fn import_html_file(
    path: &Path,
    warnings: &mut Vec<ImportWarning>,
) -> Result<RawNode, ImportError> {
    let text = read_utf8(path)?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Html")
        .to_owned();
    let content = parse_html(&text, warnings);
    Ok(RawNode::new(name, Syntax::Rich).with_content(content))
}

/// HTML tags whose whole subtree is dropped (upstream `INVALID_HTML_TAGS`).
const INVALID_TAGS: [&str; 4] = ["script", "title", "head", "html"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    WaitBody,
    Body,
    Table,
}

#[derive(Debug, Clone, Default)]
struct StyleFrame {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    scale: Option<TextScale>,
    family: Option<FontFamily>,
    fg: Option<String>,
    bg: Option<String>,
    link: Option<String>,
    justify: Option<Justification>,
}

#[derive(Debug, Clone)]
struct HtmlEvent {
    name: String,
    close: bool,
    attrs: Vec<(String, String)>,
    self_close: bool,
}

#[derive(Debug, Default)]
struct TableCell {
    text: String,
}

/// Parse an HTML fragment into [`NodeContent`]. Warnings are collected into `warnings`.
pub fn parse_html(html: &str, warnings: &mut Vec<ImportWarning>) -> NodeContent {
    // Upstream wraps fragments that carry no `<body>` in a minimal document
    // (ct_parser_html.cc:184-191); mirror that so standalone slices still parse.
    let lower = html.to_ascii_lowercase();
    let html: String = if lower.contains("<body") {
        html.to_owned()
    } else {
        format!("<html><head></head><body>{html}</body></html>")
    };
    let mut parser = HtmlParser {
        html: &html,
        pos: 0,
        builder: RichBuilder::new(),
        warnings,
        state: State::WaitBody,
        style_stack: vec![StyleFrame::default()],
        valid: true,
        preserve_stack: vec![false],
        list_type: 'u',
        list_num: 1,
        list_level: -1,
        table: Vec::new(),
        td_open: false,
    };
    parser.run();
    parser.builder.finish()
}

struct HtmlParser<'a> {
    html: &'a str,
    pos: usize,
    builder: RichBuilder,
    warnings: &'a mut Vec<ImportWarning>,
    state: State,
    style_stack: Vec<StyleFrame>,
    valid: bool,
    preserve_stack: Vec<bool>,
    list_type: char,
    list_num: i32,
    list_level: i32,
    table: Vec<Vec<TableCell>>,
    td_open: bool,
}

impl<'a> HtmlParser<'a> {
    fn run(&mut self) {
        while self.pos < self.html.len() {
            match self.html[self.pos..].find('<') {
                Some(rel) => {
                    let text = &self.html[self.pos..self.pos + rel];
                    self.handle_text(text);
                    self.pos += rel;
                    match self.next_event() {
                        Some(event) => self.dispatch(event),
                        None => continue,
                    }
                }
                None => {
                    let text = &self.html[self.pos..];
                    self.handle_text(text);
                    self.pos = self.html.len();
                }
            }
        }
    }

    fn next_event(&mut self) -> Option<HtmlEvent> {
        let rest = &self.html[self.pos..];
        if rest.starts_with("<!--") {
            if let Some(end) = rest.find("-->") {
                self.pos += end + 3;
            } else {
                self.pos = self.html.len();
            }
            return None;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            if let Some(end) = rest.find('>') {
                self.pos += end + 1;
            } else {
                self.pos = self.html.len();
            }
            return None;
        }
        let close = rest.starts_with("</");
        let mut i = 1; // skip the leading '<'
        let bytes = rest.as_bytes();
        if close {
            i += 1; // skip the '/'
        }
        let start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b':')
        {
            i += 1;
        }
        let name = rest[start..i].to_lowercase();
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut self_close = false;
        loop {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] == b'>' {
                break;
            }
            if bytes[i] == b'/' {
                self_close = true;
                i += 1;
                continue;
            }
            let a_start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && bytes[i] != b'='
                && bytes[i] != b'>'
                && bytes[i] != b'/'
            {
                i += 1;
            }
            let a_name = rest[a_start..i].to_lowercase();
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let mut a_value = String::new();
            if i < bytes.len() && bytes[i] == b'=' {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                    let q = bytes[i];
                    i += 1;
                    let v_start = i;
                    while i < bytes.len() && bytes[i] != q {
                        i += 1;
                    }
                    a_value = rest[v_start..i].to_owned();
                    i += 1;
                } else {
                    let v_start = i;
                    while i < bytes.len()
                        && !bytes[i].is_ascii_whitespace()
                        && bytes[i] != b'>'
                        && bytes[i] != b'/'
                    {
                        i += 1;
                    }
                    a_value = rest[v_start..i].to_owned();
                }
            }
            attrs.push((a_name, a_value));
        }
        if i < bytes.len() && bytes[i] == b'>' {
            i += 1;
        }
        self.pos += i;
        Some(HtmlEvent {
            name,
            close,
            attrs,
            self_close,
        })
    }

    fn dispatch(&mut self, event: HtmlEvent) {
        let invalid = INVALID_TAGS.contains(&event.name.as_str());
        if invalid {
            // Upstream mirrors a `_parsing_valid_tag` bool: every open tag pushes a
            // frame and every close tag pops one, so invalid tags participate in
            // the same 1:1 stack balance before the subtree is dropped.
            if event.close {
                self.valid = true;
                self.pop_frame();
            } else {
                self.valid = false;
                self.push_frame();
            }
            return;
        }
        self.valid = true;

        if event.close {
            self.handle_endtag(&event.name);
            self.pop_frame();
            return;
        }

        self.push_frame();
        self.handle_starttag(&event);
        if event.self_close {
            self.pop_frame();
        }
    }

    /// Push a cloned baseline frame for the just-opened tag (upstream 1:1).
    fn push_frame(&mut self) {
        let frame = self.style_stack.last().cloned().unwrap_or_default();
        self.style_stack.push(frame);
        self.preserve_stack.push(self.preserve_ws());
    }

    /// Pop the frame for the just-closed tag; the baseline frame never leaves.
    fn pop_frame(&mut self) {
        if self.style_stack.len() > 1 {
            self.style_stack.pop();
        }
        if self.preserve_stack.len() > 1 {
            self.preserve_stack.pop();
        }
    }

    fn attr<'b>(event: &'b HtmlEvent, name: &str) -> Option<&'b str> {
        event
            .attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn handle_starttag(&mut self, event: &HtmlEvent) {
        match self.state {
            State::WaitBody => {
                if event.name == "body" {
                    self.state = State::Body;
                    self.builder.trim_trailing_space();
                }
            }
            State::Body => match event.name.as_str() {
                "strong" | "b" => self.apply_frame(|f| f.bold = true),
                "i" | "em" => self.apply_frame(|f| f.italic = true),
                "u" => self.apply_frame(|f| f.underline = true),
                "s" => self.apply_frame(|f| f.strike = true),
                "code" => {
                    self.apply_frame(|f| f.family = Some(FontFamily::Monospace));
                    self.parse_style_attrs(event);
                }
                "span" | "font" => self.parse_style_attrs(event),
                "p" | "div" | "blockquote" => {
                    self.builder.trim_trailing_space();
                    self.parse_style_attrs(event);
                }
                "sup" => self.apply_frame(|f| f.scale = Some(TextScale::Sup)),
                "sub" => self.apply_frame(|f| f.scale = Some(TextScale::Sub)),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    self.builder.trim_trailing_space();
                    self.builder.add_newline();
                    let scale = match event.name.as_str() {
                        "h1" => Some(TextScale::H1),
                        "h2" => Some(TextScale::H2),
                        "h3" => Some(TextScale::H3),
                        "h4" => Some(TextScale::H4),
                        "h5" => Some(TextScale::H5),
                        _ => Some(TextScale::H6),
                    };
                    self.apply_frame(|f| f.scale = scale);
                    if let Some(align) = Self::attr(event, "align")
                        && let Some(j) = Justification::parse(align.trim())
                    {
                        self.apply_frame(|f| f.justify = Some(j));
                    }
                }
                "a" => {
                    if let Some(href) = Self::attr(event, "href")
                        && href.len() > 7
                    {
                        let link = normalize_link(href);
                        self.apply_frame(|f| f.link = Some(link.clone()));
                    }
                }
                "br" => {
                    self.builder.trim_trailing_space();
                    self.builder.add_newline();
                }
                "ol" => {
                    self.builder.trim_trailing_space();
                    self.list_type = 'o';
                    self.list_num = 1;
                }
                "ul" => {
                    self.builder.trim_trailing_space();
                    self.list_type = 'u';
                    self.list_num = 0;
                    if self.list_level < (CHARS_LISTBUL.len() as i32) - 1 {
                        self.list_level += 1;
                    }
                }
                "li" => {
                    self.builder.trim_trailing_space();
                    if self.list_type == 'u' {
                        let marker = if self.list_level < 0 {
                            format!("{} ", CHARS_LISTBUL[0])
                        } else {
                            let idx = (self.list_level as usize).min(CHARS_LISTBUL.len() - 1);
                            format!("{} ", CHARS_LISTBUL[idx])
                        };
                        let style = self.current_style();
                        self.builder.push_text(&marker, &style, self.preserve_ws());
                    } else {
                        let marker = format!("{}. ", self.list_num);
                        self.list_num += 1;
                        let style = self.current_style();
                        self.builder.push_text(&marker, &style, self.preserve_ws());
                    }
                }
                "img" | "v:imagedata" => {
                    if let Some(src) = Self::attr(event, "src") {
                        self.warnings.push(ImportWarning::new(
                            "image_dropped",
                            format!("embedded image '{src}' is not decoded (KD-IM-01)"),
                        ));
                    }
                }
                "pre" => {
                    self.builder.trim_trailing_space();
                    if let Some(last) = self.preserve_stack.last_mut() {
                        *last = true;
                    }
                }
                "hr" => self.builder.trim_trailing_space(),
                "dt" => {
                    self.builder.trim_trailing_space();
                    self.builder.add_newline();
                }
                "dd" => {
                    self.builder.trim_trailing_space();
                    self.builder.add_newline();
                    let style = self.current_style();
                    self.builder.push_text("\t", &style, self.preserve_ws());
                }
                "table" => {
                    self.builder.trim_trailing_space();
                    self.table.clear();
                    self.td_open = false;
                    self.state = State::Table;
                }
                _ => {}
            },
            State::Table => match event.name.as_str() {
                "div" if self.table.is_empty() => {
                    self.table.clear();
                    self.td_open = false;
                    self.state = State::Body;
                }
                "table" => {
                    self.table.clear();
                    self.td_open = false;
                }
                "tr" => {
                    self.table.push(Vec::new());
                    self.td_open = false;
                }
                "td" | "th" => {
                    self.td_open = true;
                    self.builder.trim_trailing_space();
                    if self.table.is_empty() {
                        self.table.push(Vec::new());
                    }
                    self.table.last_mut().unwrap().push(TableCell {
                        text: String::new(),
                    });
                }
                "img" | "v:imagedata" => {
                    if let Some(src) = Self::attr(event, "src") {
                        self.warnings.push(ImportWarning::new(
                            "image_dropped",
                            format!("embedded image '{src}' is not decoded (KD-IM-01)"),
                        ));
                    }
                }
                "br" if self.td_open => {
                    if let Some(cell) = self.table.last_mut().and_then(|r| r.last_mut()) {
                        cell.text.push('\n');
                    }
                }
                "p" if self.td_open => self.builder.trim_trailing_space(),
                "ol" if self.td_open => {
                    self.list_type = 'o';
                    self.list_num = 1;
                }
                "ul" if self.td_open => {
                    self.list_type = 'u';
                    self.list_num = 0;
                }
                "li" if self.td_open => {
                    self.builder.trim_trailing_space();
                    if let Some(cell) = self.table.last_mut().and_then(|r| r.last_mut()) {
                        if self.list_type == 'u' {
                            cell.text.push_str(&format!("{} ", CHARS_LISTBUL[0]));
                        } else {
                            cell.text.push_str(&format!("{}. ", self.list_num));
                            self.list_num += 1;
                        }
                    }
                }
                _ => {}
            },
        }
    }

    fn handle_endtag(&mut self, name: &str) {
        match self.state {
            State::WaitBody => {
                if name == "style" {
                    self.state = State::Body;
                }
            }
            State::Body => match name {
                "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => {
                    self.builder.trim_trailing_space();
                    self.builder.add_newline();
                }
                "ul" => {
                    self.builder.trim_trailing_space();
                    if self.list_level >= 0 {
                        self.list_level -= 1;
                    }
                    self.builder.add_newline();
                }
                "ol" | "blockquote" => self.builder.trim_trailing_space(),
                "pre" => self.builder.trim_trailing_space(),
                _ => {}
            },
            State::Table => match name {
                "p" | "li" => {
                    if self.td_open {
                        self.builder.trim_trailing_space();
                        if let Some(cell) = self.table.last_mut().and_then(|r| r.last_mut()) {
                            cell.text.push('\n');
                        }
                    }
                }
                "td" | "th" => {
                    self.builder.trim_trailing_space();
                    self.td_open = false;
                }
                "table" => {
                    self.builder.trim_trailing_space();
                    self.degrade_table();
                    self.state = State::Body;
                    self.builder.add_newline();
                }
                _ => {}
            },
        }
    }

    fn degrade_table(&mut self) {
        if self.table.is_empty() {
            return;
        }
        let lines: Vec<String> = self
            .table
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| collapse_inline(&cell.text))
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
            .collect();
        let text = lines.join("\n");
        if !text.is_empty() {
            let style = self.current_style();
            self.builder.push_text(&text, &style, false);
        }
        self.table.clear();
    }

    fn handle_text(&mut self, text: &str) {
        if text.is_empty() || !self.valid {
            return;
        }
        let decoded = decode_entities(text, self.warnings);
        match self.state {
            State::WaitBody => {}
            State::Body => {
                let style = self.current_style();
                self.builder.push_text(&decoded, &style, self.preserve_ws());
            }
            State::Table => {
                if self.td_open
                    && let Some(cell) = self.table.last_mut().and_then(|r| r.last_mut())
                {
                    cell.text.push_str(&decoded);
                }
            }
        }
    }

    fn apply_frame(&mut self, f: impl Fn(&mut StyleFrame)) {
        if let Some(top) = self.style_stack.last_mut() {
            f(top);
        }
    }

    fn parse_style_attrs(&mut self, event: &HtmlEvent) {
        if let Some(style) = Self::attr(event, "style") {
            parse_style(style, &mut self.style_stack, &mut self.preserve_stack);
        }
        if let Some(color) = Self::attr(event, "color") {
            let color = color.trim().to_owned();
            if !color.is_empty() {
                self.apply_frame(|f| f.fg = Some(color.clone()));
            }
        }
    }

    fn current_style(&mut self) -> SpanStyle {
        let mut style = SpanStyle::default();
        let mut justify = None;
        for frame in &self.style_stack {
            if frame.bold {
                style.weight = Some(Weight::Heavy);
            }
            if frame.italic {
                style.italic = true;
            }
            if frame.underline {
                style.underline = true;
            }
            if frame.strike {
                style.strikethrough = true;
            }
            if frame.scale.is_some() {
                style.scale = frame.scale;
            }
            if frame.family.is_some() {
                style.family = frame.family;
            }
            if let Some(v) = &frame.fg {
                style.foreground = Some(v.clone());
            }
            if let Some(v) = &frame.bg {
                style.background = Some(v.clone());
            }
            if let Some(v) = &frame.link {
                style.link = Some(v.clone());
            }
            if frame.justify.is_some() {
                justify = frame.justify;
            }
        }
        self.builder.set_justification(justify);
        style
    }

    fn preserve_ws(&self) -> bool {
        self.preserve_stack.last().copied().unwrap_or(false)
    }
}

fn parse_style(style: &str, stack: &mut [StyleFrame], preserve: &mut [bool]) {
    let Some(top) = stack.last_mut() else {
        return;
    };
    for part in style.split(';') {
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        let name = name.trim().to_lowercase();
        let value = value.trim().to_lowercase();
        match name.as_str() {
            "text-align" => {
                if let Some(j) = Justification::parse(&value) {
                    top.justify = Some(j);
                }
            }
            "color" => top.fg = Some(value.clone()),
            "background" | "background-color" => top.bg = Some(value.clone()),
            "text-decoration" => {
                if value == "underline" || value.starts_with("underline") {
                    top.underline = true;
                } else if value == "line-through" {
                    top.strike = true;
                }
            }
            "font-weight" if value == "bold" || value == "bolder" || value == "700" => {
                top.bold = true;
            }
            "font-style" if value == "italic" => top.italic = true,
            "font-size" => {
                if let Ok(size) = value.replace("pt", "").parse::<i32>() {
                    if size > 0 && size < 11 {
                        top.scale = Some(TextScale::Small);
                    } else if (13..19).contains(&size) {
                        top.scale = Some(TextScale::H3);
                    } else if size >= 19 {
                        top.scale = Some(TextScale::H2);
                    }
                }
            }
            "white-space" => {
                if let Some(last) = preserve.last_mut() {
                    *last = matches!(value.as_str(), "pre" | "pre-wrap" | "break-spaces");
                }
            }
            _ => {}
        }
    }
}

/// Decode HTML entities. Unknown entities are kept verbatim with a warning.
pub fn decode_entities(input: &str, warnings: &mut Vec<ImportWarning>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let ch = input[i..].chars().next().unwrap_or('\u{20}');
        if ch != '&' {
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let Some(semi) = input[i..].find(';') else {
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };
        let entity = &input[i + 1..i + semi];
        match decode_named(entity) {
            Some(decoded) => {
                out.push(decoded);
                i += semi + 1;
                continue;
            }
            None => {
                warnings.push(ImportWarning::new(
                    "unknown_entity",
                    format!("unknown HTML entity '&{entity};' kept verbatim"),
                ));
            }
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn decode_named(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{a0}'),
        other => {
            if let Some(num) = other.strip_prefix('#') {
                if let Some(hex) = num.strip_prefix("x") {
                    u32::from_str_radix(hex, 16)
                        .ok()
                        .and_then(std::char::from_u32)
                } else {
                    num.parse::<u32>().ok().and_then(std::char::from_u32)
                }
            } else {
                None
            }
        }
    }
}

/// Split the first `<h1>...</h1>` off the fragment.
///
/// Returns the heading text and the body with the heading element removed.
pub fn split_first_h1(html: &str) -> (Option<String>, String) {
    let lower = html.to_lowercase();
    let Some(open) = lower.find("<h1") else {
        return (None, html.to_owned());
    };
    let Some(after) = html[open..].find('>') else {
        return (None, html.to_owned());
    };
    let after = open + after + 1;
    let Some(close) = lower[after..].find("</h1>") else {
        return (None, html.to_owned());
    };
    let close = after + close;
    let after_close = close + "</h1>".len();
    let title = Some(strip_tags(&html[after..close]));
    let body = format!("{}{}", &html[..open], &html[after_close..]);
    (title, body)
}

fn strip_tags(input: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_owned()
}
