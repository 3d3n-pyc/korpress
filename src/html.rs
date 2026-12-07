//! HTML minifier.
//!
//! A tolerant, streaming tokenizer: it never builds a tree, it only needs to
//! know where tags, comments and raw-text elements start and stop.
//!
//! Whitespace follows browser behavior. A run of whitespace in text collapses
//! to one space, and disappears next to block-level tags (where it is not
//! rendered). It is kept verbatim in `<pre>`, `<textarea>`, and in inline
//! `<script>` / `<style>` content that cannot be minified.

use crate::{css, js};

/// Options for [`minify`].
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // independent user-facing switches
pub struct Options {
    /// Collapse and drop insignificant whitespace in text. Default: `true`.
    pub collapse_whitespace: bool,
    /// Remove comments (conditional comments are always kept). Default: `true`.
    pub remove_comments: bool,
    /// Minify `<style>` and `style=""`. Default: `true`.
    pub minify_css: bool,
    /// Minify `<script>`. Default: `true`.
    pub minify_js: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            collapse_whitespace: true,
            remove_comments: true,
            minify_css: true,
            minify_js: true,
        }
    }
}

/// Minifies an HTML document or fragment.
#[must_use]
pub fn minify(src: &str, opts: &Options) -> String {
    let mut m = Minifier::new(src, opts);
    m.run();
    m.out
}

const BLOCK: &[&str] = &[
    "html",
    "head",
    "body",
    "title",
    "div",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "table",
    "caption",
    "colgroup",
    "col",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "form",
    "fieldset",
    "legend",
    "section",
    "article",
    "aside",
    "nav",
    "header",
    "footer",
    "main",
    "address",
    "blockquote",
    "figure",
    "figcaption",
    "hr",
    "pre",
    "details",
    "summary",
    "menu",
    "dialog",
    "option",
    "optgroup",
    "br",
    "hgroup",
    "search",
    "center",
    "dir",
    "frameset",
    "frame",
    "noframes",
    "listing",
    "xmp",
];

/// Elements that are not rendered (or are inline-blocks): whitespace around
/// them is collapsed as if they were not there.
const TRANSPARENT: &[&str] = &[
    "area", "base", "basefont", "datalist", "link", "meta", "noembed", "noscript", "param", "rp",
    "script", "select", "source", "style", "template", "track",
];

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr", "basefont", "bgsound", "frame", "keygen",
];

const BOOLEAN_ATTRS: &[&str] = &[
    "allowfullscreen",
    "async",
    "autofocus",
    "autoplay",
    "checked",
    "controls",
    "default",
    "defer",
    "disabled",
    "formnovalidate",
    "hidden",
    "inert",
    "ismap",
    "itemscope",
    "loop",
    "multiple",
    "muted",
    "nomodule",
    "novalidate",
    "open",
    "playsinline",
    "readonly",
    "required",
    "reversed",
    "selected",
];

const JS_TYPES: &[&str] = &[
    "text/javascript",
    "application/javascript",
    "text/ecmascript",
    "application/ecmascript",
    "module",
];

const JSON_TYPES: &[&str] = &[
    "application/json",
    "application/ld+json",
    "importmap",
    "speculationrules",
];

/// Elements, inside `<svg>`, whose text is rendered: whitespace matters there.
const SVG_TEXT: &[&str] = &[
    "text",
    "tspan",
    "textpath",
    "title",
    "desc",
    "foreignobject",
];

#[inline]
fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

struct Attr<'a> {
    name: &'a str,
    value: Option<&'a str>,
}

struct Tag<'a> {
    name: &'a str,
    attrs: Vec<Attr<'a>>,
    self_closing: bool,
    /// Index right after the closing `>`.
    end: usize,
}

struct Minifier<'a> {
    src: &'a str,
    b: &'a [u8],
    pos: usize,
    out: String,
    opts: &'a Options,
    xhtml: bool,
    /// Whitespace was seen and is waiting for the next token to be written.
    pending_space: bool,
    /// Right after a block-level tag (or at the start): leading space is not rendered.
    at_boundary: bool,
    /// Depth of `<pre>` (and svg `<script>`/`<style>`): text is copied verbatim.
    verbatim: usize,
    /// Depth of `<svg>` / `<math>`.
    foreign: usize,
    /// Depth of text-bearing svg elements.
    svg_text: usize,
    /// Open elements carrying `xml:space="preserve"`, with their same-name nesting.
    preserve: Vec<(String, usize)>,
}

impl<'a> Minifier<'a> {
    fn new(src: &'a str, opts: &'a Options) -> Self {
        Minifier {
            src,
            b: src.as_bytes(),
            pos: 0,
            out: String::with_capacity(src.len() / 2 + 16),
            opts,
            xhtml: src.trim_start().starts_with("<?xml"),
            pending_space: false,
            at_boundary: true,
            verbatim: 0,
            foreign: 0,
            svg_text: 0,
            preserve: Vec::new(),
        }
    }

    fn run(&mut self) {
        let n = self.b.len();
        while self.pos < n {
            if self.b[self.pos] == b'<' && self.pos + 1 < n {
                let c = self.b[self.pos + 1];
                if self.src[self.pos..].starts_with("<!--") {
                    self.comment();
                    continue;
                }
                if self.src[self.pos..].starts_with("<![CDATA[") {
                    let end = self.src[self.pos..]
                        .find("]]>")
                        .map_or(n, |k| self.pos + k + 3);
                    let s = &self.src[self.pos..end];
                    self.write_inline_raw(s);
                    self.pos = end;
                    continue;
                }
                if c == b'!' || c == b'?' {
                    let end = self.find_byte(b'>', self.pos).map_or(n, |k| k + 1);
                    let s = &self.src[self.pos..end];
                    self.write_block_raw(s);
                    self.pos = end;
                    continue;
                }
                if c == b'/' && self.pos + 2 < n && self.b[self.pos + 2].is_ascii_alphabetic() {
                    self.end_tag();
                    continue;
                }
                if c.is_ascii_alphabetic() {
                    self.start_tag();
                    continue;
                }
            }
            self.text();
        }
    }

    fn find_byte(&self, c: u8, from: usize) -> Option<usize> {
        self.b[from..]
            .iter()
            .position(|&x| x == c)
            .map(|k| from + k)
    }

    // -- text ------------------------------------------------------------

    fn text(&mut self) {
        let n = self.b.len();
        // A text node runs to the next `<` that starts a tag, comment or declaration.
        let mut end = self.pos + 1;
        while end < n {
            match self.find_byte(b'<', end) {
                None => {
                    end = n;
                    break;
                }
                Some(k) => {
                    let next = self.b.get(k + 1).copied().unwrap_or(0);
                    if next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?') {
                        end = k;
                        break;
                    }
                    end = k + 1;
                }
            }
        }
        let text = &self.src[self.pos..end];
        self.pos = end;

        if self.verbatim > 0 || !self.opts.collapse_whitespace {
            self.out.push_str(text);
            self.pending_space = false;
            self.at_boundary = false;
            return;
        }
        let trimmed = text.trim_matches(|c: char| c.is_ascii() && is_ws(c as u8));
        if trimmed.is_empty() {
            if self.foreign > 0 && self.svg_text == 0 {
                return;
            }
            self.pending_space = true;
            return;
        }
        let lead =
            trimmed.len() != text.len() && text.as_bytes().first().is_some_and(|&c| is_ws(c));
        let trail = text.as_bytes().last().is_some_and(|&c| is_ws(c));
        if lead {
            self.pending_space = true;
        }
        if self.pending_space && !self.at_boundary {
            self.out.push(' ');
        }
        self.pending_space = false;
        push_collapsed(&mut self.out, trimmed);
        self.at_boundary = false;
        if trail {
            self.pending_space = true;
        }
    }

    // -- comments and other markup --------------------------------------

    fn comment(&mut self) {
        let n = self.b.len();
        let start = self.pos;
        let end = comment_end(&self.src[start + 4..]).map_or(n, |k| start + 4 + k);
        let all = &self.src[start..end];
        let inner = all.trim_start_matches("<!--");
        let conditional = inner.starts_with("[if")
            || inner.starts_with("<![endif]")
            || inner.contains("<![endif]");
        self.pos = end;
        // Removing a comment must not join a text `<` or `</` to what follows.
        let joins = self.out.ends_with('<') || self.out.ends_with("</");
        if conditional || joins || !self.opts.remove_comments {
            self.write_inline_raw(all);
        }
    }

    fn write_inline_raw(&mut self, s: &str) {
        if self.verbatim == 0 && self.pending_space && !self.at_boundary {
            self.out.push(' ');
        }
        self.pending_space = false;
        self.out.push_str(s);
        self.at_boundary = false;
    }

    fn write_block_raw(&mut self, s: &str) {
        self.pending_space = false;
        self.out.push_str(s);
        self.at_boundary = true;
    }

    // -- tags ------------------------------------------------------------

    fn parse_start_tag(&self, at: usize) -> Tag<'a> {
        let src = self.src;
        let bytes = self.b;
        let len = bytes.len();
        let mut cur = at + 1;
        let name_start = cur;
        while cur < len
            && !is_ws(bytes[cur])
            && bytes[cur] != b'>'
            && !(bytes[cur] == b'/' && cur + 1 < len && bytes[cur + 1] == b'>')
        {
            cur += 1;
        }
        let name = &src[name_start..cur];
        let mut attrs = Vec::new();
        let mut self_closing = false;
        loop {
            while cur < len
                && (is_ws(bytes[cur])
                    || (bytes[cur] == b'/' && !(cur + 1 < len && bytes[cur + 1] == b'>')))
            {
                cur += 1;
            }
            if cur >= len {
                break;
            }
            if bytes[cur] == b'>' {
                cur += 1;
                break;
            }
            if bytes[cur] == b'/' {
                self_closing = true;
                cur += 2;
                break;
            }
            let a_start = cur;
            // A leading `=` belongs to the name, like in the HTML spec.
            cur += 1;
            while cur < len
                && !is_ws(bytes[cur])
                && bytes[cur] != b'='
                && bytes[cur] != b'>'
                && !(bytes[cur] == b'/' && cur + 1 < len && bytes[cur + 1] == b'>')
            {
                cur += 1;
            }
            let aname = &src[a_start..cur];
            let mut look = cur;
            while look < len && is_ws(bytes[look]) {
                look += 1;
            }
            if look < len && bytes[look] == b'=' {
                look += 1;
                while look < len && is_ws(bytes[look]) {
                    look += 1;
                }
                if look < len && (bytes[look] == b'"' || bytes[look] == b'\'') {
                    let quote = bytes[look];
                    let val_start = look + 1;
                    let mut val_end = val_start;
                    while val_end < len && bytes[val_end] != quote {
                        val_end += 1;
                    }
                    attrs.push(Attr {
                        name: aname,
                        value: Some(&src[val_start..val_end]),
                    });
                    cur = (val_end + 1).min(len);
                } else {
                    let val_start = look;
                    let mut val_end = val_start;
                    while val_end < len && !is_ws(bytes[val_end]) && bytes[val_end] != b'>' {
                        val_end += 1;
                    }
                    attrs.push(Attr {
                        name: aname,
                        value: Some(&src[val_start..val_end]),
                    });
                    cur = val_end;
                }
            } else {
                attrs.push(Attr {
                    name: aname,
                    value: None,
                });
            }
        }
        Tag {
            name,
            attrs,
            self_closing,
            end: cur,
        }
    }

    fn start_tag(&mut self) {
        let tag = self.parse_start_tag(self.pos);
        self.pos = tag.end;
        let name_lc = tag.name.to_ascii_lowercase();
        let in_foreign = self.foreign > 0;
        let is_block = !in_foreign && BLOCK.contains(&name_lc.as_str());
        let is_void = !in_foreign && VOID.contains(&name_lc.as_str());
        let transparent = !in_foreign && TRANSPARENT.contains(&name_lc.as_str());
        if !transparent {
            self.before_tag(is_block);
        }

        self.out.push('<');
        self.out.push_str(tag.name);
        let quote_all = in_foreign || self.xhtml || name_lc == "svg" || name_lc == "math";
        self.attributes(&name_lc, &tag, quote_all, in_foreign);
        if tag.self_closing && (in_foreign || self.xhtml || name_lc == "svg" || name_lc == "math") {
            self.out.push_str("/>");
        } else {
            self.out.push('>');
        }
        if !transparent {
            self.at_boundary = is_block;
        }
        self.start_preserve(&name_lc, &tag, is_void);

        let opens_foreign = !in_foreign && (name_lc == "svg" || name_lc == "math");
        if opens_foreign && !tag.self_closing {
            self.foreign += 1;
        } else if in_foreign && !tag.self_closing {
            self.foreign_start(&name_lc);
        }
        if is_void || (tag.self_closing && (in_foreign || opens_foreign)) {
            return;
        }
        if in_foreign || opens_foreign {
            return;
        }
        match name_lc.as_str() {
            "pre" | "listing" => self.verbatim += 1,
            "script" | "style" | "textarea" | "title" | "xmp" => self.raw_text(&name_lc, &tag),
            _ => {}
        }
    }

    /// Tracks an element carrying `xml:space="preserve"`: its text is kept verbatim.
    fn start_preserve(&mut self, name_lc: &str, tag: &Tag<'a>, is_void: bool) {
        if tag.self_closing || is_void {
            return;
        }
        if let Some(top) = self.preserve.last_mut().filter(|t| t.0 == name_lc) {
            top.1 += 1;
            return;
        }
        let preserved = tag.attrs.iter().any(|a| {
            a.name.eq_ignore_ascii_case("xml:space")
                && a.value.is_some_and(|v| v.trim() == "preserve")
        });
        if preserved {
            self.preserve.push((name_lc.to_string(), 0));
            self.verbatim += 1;
        }
    }

    /// Closes the `xml:space="preserve"` scope that `name_lc` opened, if any.
    fn end_preserve(&mut self, name_lc: &str) {
        match self.preserve.last_mut() {
            Some(top) if top.0 == name_lc && top.1 > 0 => top.1 -= 1,
            Some(top) if top.0 == name_lc => {
                self.preserve.pop();
                self.verbatim = self.verbatim.saturating_sub(1);
            }
            _ => {}
        }
    }

    /// Bookkeeping for an element opened inside svg/math.
    fn foreign_start(&mut self, name_lc: &str) {
        if matches!(name_lc, "pre" | "listing" | "textarea" | "xmp") {
            self.verbatim += 1;
        }
        if SVG_TEXT.contains(&name_lc) {
            self.svg_text += 1;
        }
        if name_lc == "script" || name_lc == "style" {
            self.verbatim += 1;
        }
        if name_lc == "svg" || name_lc == "math" {
            self.foreign += 1;
        }
    }

    fn before_tag(&mut self, is_block: bool) {
        if self.verbatim > 0 || !self.opts.collapse_whitespace {
            return;
        }
        if is_block {
            self.pending_space = false;
        } else {
            if self.pending_space && !self.at_boundary {
                self.out.push(' ');
            }
            self.pending_space = false;
        }
    }

    fn end_tag(&mut self) {
        let b = self.b;
        let n = b.len();
        let mut i = self.pos + 2;
        let s = i;
        while i < n && !is_ws(b[i]) && b[i] != b'>' {
            i += 1;
        }
        let name = &self.src[s..i];
        let end = self.find_byte(b'>', i).map_or(n, |k| k + 1);
        self.pos = end;
        let name_lc = name.to_ascii_lowercase();

        let in_foreign = self.foreign > 0;
        let is_block = !in_foreign && BLOCK.contains(&name_lc.as_str());
        let transparent = !in_foreign && TRANSPARENT.contains(&name_lc.as_str());
        self.end_preserve(&name_lc);
        if in_foreign {
            if matches!(name_lc.as_str(), "pre" | "listing" | "textarea" | "xmp") {
                self.verbatim = self.verbatim.saturating_sub(1);
            }
            if SVG_TEXT.contains(&name_lc.as_str()) {
                self.svg_text = self.svg_text.saturating_sub(1);
            }
            if name_lc == "script" || name_lc == "style" {
                self.verbatim = self.verbatim.saturating_sub(1);
            }
            if name_lc == "svg" || name_lc == "math" {
                self.foreign -= 1;
            }
        } else if name_lc == "pre" || name_lc == "listing" {
            self.verbatim = self.verbatim.saturating_sub(1);
        }
        if !transparent {
            self.before_tag(is_block);
        }
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push('>');
        if !transparent {
            self.at_boundary = is_block;
        }
    }

    // -- raw text elements -------------------------------------------------

    fn raw_text(&mut self, name_lc: &str, tag: &Tag<'a>) {
        let n = self.b.len();
        let (boundary, pending) = (self.at_boundary, self.pending_space);
        let close = find_close_tag(self.src, self.pos, name_lc).unwrap_or(n);
        let content = &self.src[self.pos..close];
        self.pos = close;
        if content.is_empty() {
            return;
        }
        let type_attr = tag
            .attrs
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("type"))
            .and_then(|a| a.value)
            .map(|v| v.trim().to_ascii_lowercase());

        let minified = match name_lc {
            "script" => match type_attr.as_deref() {
                None | Some("") => self.script(content),
                Some(t) if JS_TYPES.contains(&t) => self.script(content),
                Some(t) if JSON_TYPES.contains(&t) => Some(minify_json(content)),
                _ => None,
            },
            "style" => match type_attr.as_deref() {
                None | Some("" | "text/css") if self.opts.minify_css => {
                    let out = css::minify(content);
                    safe_for(&out, "style")
                }
                _ => None,
            },
            "title" if self.opts.collapse_whitespace => {
                let mut s = String::new();
                push_collapsed(
                    &mut s,
                    content.trim_matches(|c: char| c.is_ascii() && is_ws(c as u8)),
                );
                Some(s)
            }
            _ => None,
        };
        match minified {
            Some(s) => self.out.push_str(&s),
            None => self.out.push_str(content),
        }
        if name_lc == "script" || name_lc == "style" {
            (self.at_boundary, self.pending_space) = (boundary, pending);
        } else {
            self.at_boundary = false;
            self.pending_space = false;
        }
    }

    fn script(&self, content: &str) -> Option<String> {
        if !self.opts.minify_js {
            return None;
        }
        let opts = js::Options {
            drop_final_semicolon: true,
            ..js::Options::default()
        };
        let out = js::minify_with(content, &opts).ok()?;
        safe_for(&out, "script")
    }

    // -- attributes ------------------------------------------------------

    fn attributes(&mut self, tag_lc: &str, tag: &Tag<'a>, quote_all: bool, in_foreign: bool) {
        for a in &tag.attrs {
            let name_lc = a.name.to_ascii_lowercase();
            let Some(raw) = a.value else {
                self.out.push(' ');
                self.out.push_str(a.name);
                continue;
            };
            if !in_foreign && !self.xhtml {
                if BOOLEAN_ATTRS.contains(&name_lc.as_str())
                    && (raw.is_empty() || raw.eq_ignore_ascii_case(&name_lc))
                {
                    self.out.push(' ');
                    self.out.push_str(a.name);
                    continue;
                }
                // Defaults that browsers assume anyway.
                let t = raw.trim().to_ascii_lowercase();
                if name_lc == "type"
                    && ((tag_lc == "script" && (t.is_empty() || t == "text/javascript"))
                        || ((tag_lc == "style" || tag_lc == "link") && t == "text/css"))
                {
                    continue;
                }
            }
            let value: String = match name_lc.as_str() {
                "class" => {
                    let mut s = String::new();
                    push_collapsed(
                        &mut s,
                        raw.trim_matches(|c: char| c.is_ascii() && is_ws(c as u8)),
                    );
                    if s.is_empty() {
                        continue;
                    }
                    s
                }
                "style" if self.opts.minify_css && !in_foreign => {
                    let s = css::minify_declarations(&decode_char_refs(raw));
                    if s.is_empty() {
                        continue;
                    }
                    s.replace('&', "&amp;")
                }
                "href" | "src" | "action" | "poster" | "cite" | "data" | "formaction" => raw
                    .trim_matches(|c: char| c.is_ascii() && is_ws(c as u8))
                    .to_string(),
                _ => raw.to_string(),
            };
            self.out.push(' ');
            self.out.push_str(a.name);
            self.out.push('=');
            push_attr_value(&mut self.out, &value, quote_all);
        }
    }
}

/// Index just after the `-->` (or `--!>`) that ends a comment whose body starts at `body`.
fn comment_end(body: &str) -> Option<usize> {
    if body.starts_with('>') {
        return Some(1);
    }
    if body.starts_with("->") {
        return Some(2);
    }
    let a = body.find("-->").map(|k| k + 3);
    let b = body.find("--!>").map(|k| k + 4);
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    }
}

/// Decodes the character references CSS cares about (`&amp;`, `&#39;`, `&#x27;`...).
fn decode_char_refs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest
            .find(';')
            .filter(|&k| k <= 10)
            .and_then(|k| char_ref(&rest[1..k]).map(|c| (c, k + 1)));
        if let Some((c, len)) = decoded {
            out.push(c);
            rest = &rest[len..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The character a reference body (between `&` and `;`) stands for.
fn char_ref(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let num = name.strip_prefix('#')?;
            let code = match num.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => num.parse().ok()?,
            };
            char::from_u32(code).filter(|&c| c != '\0')
        }
    }
}

/// Collapses ASCII whitespace runs into a single space.
fn push_collapsed(out: &mut String, s: &str) {
    let mut in_ws = false;
    for ch in s.chars() {
        if ch.is_ascii() && is_ws(ch as u8) {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            in_ws = false;
            out.push(ch);
        }
    }
}

fn push_attr_value(out: &mut String, v: &str, quote_all: bool) {
    let unquotable = !v.is_empty()
        && !v
            .bytes()
            .any(|c| is_ws(c) || matches!(c, b'"' | b'\'' | b'=' | b'<' | b'>' | b'`'));
    if unquotable && !quote_all {
        out.push_str(v);
    } else if !v.contains('"') {
        out.push('"');
        out.push_str(v);
        out.push('"');
    } else if !v.contains('\'') {
        out.push('\'');
        out.push_str(v);
        out.push('\'');
    } else {
        out.push('"');
        out.push_str(&v.replace('"', "&quot;"));
        out.push('"');
    }
}

/// Index of the `</name` that ends a raw-text element, searched from `from`.
fn find_close_tag(src: &str, from: usize, name_lc: &str) -> Option<usize> {
    let b = src.as_bytes();
    let nb = name_lc.as_bytes();
    let mut i = from;
    while i + 2 + nb.len() <= b.len() {
        if b[i] == b'<' && b[i + 1] == b'/' && b[i + 2..i + 2 + nb.len()].eq_ignore_ascii_case(nb) {
            let after = b.get(i + 2 + nb.len()).copied().unwrap_or(b'>');
            if is_ws(after) || after == b'>' || after == b'/' {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Minified code must not be able to close its own element or open a legacy comment.
fn safe_for(out: &str, element: &str) -> Option<String> {
    let lower = out.to_ascii_lowercase();
    if lower.contains(&format!("</{element}")) || lower.contains("<!--") {
        None
    } else {
        Some(out.to_string())
    }
}

/// Removes insignificant whitespace from JSON (anything outside strings).
fn minify_json(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut run = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i = (i + 1).min(b.len());
            }
            c if is_ws(c) => {
                out.push_str(&s[run..i]);
                i += 1;
                run = i;
            }
            _ => i += 1,
        }
    }
    out.push_str(&s[run..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> String {
        minify(s, &Options::default())
    }

    #[test]
    fn comment_removal_never_joins_text_lt() {
        let a = m("<<!-- c -->script>alert(1)</script>");
        assert!(!a.starts_with("<script>"), "{a}");
        let b = m("<p><<!-- a --><!-- b -->img src=x onerror=alert(1)></p>");
        assert!(!b.contains("<img"), "{b}");
        let c = m("<p>a</<!-- c -->b></p>");
        assert!(!c.contains("</b>"), "{c}");
        assert_eq!(m("<p>a<!-- c -->b</p>"), "<p>ab</p>");
    }

    #[test]
    fn whitespace_between_blocks_goes() {
        assert_eq!(
            m("<div>\n  <p>a</p>\n  <p>b</p>\n</div>"),
            "<div><p>a</p><p>b</p></div>"
        );
        assert_eq!(
            m("<ul>\n <li> a </li>\n <li> b </li>\n</ul>"),
            "<ul><li>a</li><li>b</li></ul>"
        );
    }

    #[test]
    fn whitespace_between_inline_stays_one_space() {
        assert_eq!(
            m("<p>Hello   <b>big</b>  <i>world</i> !</p>"),
            "<p>Hello <b>big</b> <i>world</i> !</p>"
        );
        assert_eq!(m("<a>a</a> <a>b</a>"), "<a>a</a> <a>b</a>");
        assert_eq!(m("<p>a <br> b</p>"), "<p>a<br>b</p>");
    }

    #[test]
    fn pre_and_textarea_are_verbatim() {
        assert_eq!(m("<pre>\n  a   b\n</pre>"), "<pre>\n  a   b\n</pre>");
        assert_eq!(
            m("<pre><code>  x\n  y</code></pre>"),
            "<pre><code>  x\n  y</code></pre>"
        );
        assert_eq!(
            m("<textarea>\n  a   b\n</textarea>"),
            "<textarea>\n  a   b\n</textarea>"
        );
        assert_eq!(m("<p>a</p> <pre> x </pre>"), "<p>a</p><pre> x </pre>");
    }

    #[test]
    fn comments() {
        assert_eq!(m("<p>a<!-- c -->b</p>"), "<p>ab</p>");
        assert_eq!(
            m("<!--[if IE]><p>ie</p><![endif]--><p>a</p>"),
            "<!--[if IE]><p>ie</p><![endif]--><p>a</p>"
        );
        let o = Options {
            remove_comments: false,
            ..Options::default()
        };
        assert_eq!(minify("<p>a<!-- c -->b</p>", &o), "<p>a<!-- c -->b</p>");
    }

    #[test]
    fn attributes() {
        assert_eq!(
            m("<a  href = \"/x\"   class=\" a   b \" >x</a>"),
            "<a href=/x class=\"a b\">x</a>"
        );
        assert_eq!(
            m("<input disabled=\"\" checked=\"checked\" value=\"\">"),
            "<input disabled checked value=\"\">"
        );
        assert_eq!(m("<p class=\"\" id=\"a\">x</p>"), "<p id=a>x</p>");
        assert_eq!(m("<p title='a \"b\"'>x</p>"), "<p title='a \"b\"'>x</p>");
        assert_eq!(m("<img src=a.png alt=\"\">"), "<img src=a.png alt=\"\">");
        assert_eq!(m("<br/><hr />"), "<br><hr>");
        assert_eq!(
            m("<p style=\" color : red ; margin : 0px \">x</p>"),
            "<p style=color:red;margin:0>x</p>"
        );
        assert_eq!(
            m("<a href=\"x=1&amp;y=2\">x</a>"),
            "<a href=\"x=1&amp;y=2\">x</a>"
        );
    }

    #[test]
    fn redundant_type_attributes() {
        assert_eq!(
            m("<script type=\"text/javascript\">var a = 1 ;</script>"),
            "<script>var a=1</script>"
        );
        assert_eq!(
            m("<link rel=stylesheet type=\"text/css\" href=a.css>"),
            "<link rel=stylesheet href=a.css>"
        );
    }

    #[test]
    fn inline_style_and_script() {
        assert_eq!(
            m("<style>\n a { color : red }\n</style>"),
            "<style>a{color:red}</style>"
        );
        assert_eq!(
            m("<script>\n var a = 1 ;\n // x\n</script>"),
            "<script>var a=1</script>"
        );
        assert_eq!(
            m("<script type=\"module\">import a from \"b\" ;</script>"),
            "<script type=module>import a from\"b\"</script>"
        );
    }

    #[test]
    fn unminifiable_scripts_stay_verbatim() {
        assert_eq!(
            m("<script>var a = 'oops</script>"),
            "<script>var a = 'oops</script>"
        );
        assert_eq!(
            m("<script type=\"text/template\"> <b> {{x}} </b> </script>"),
            "<script type=text/template> <b> {{x}} </b> </script>"
        );
        assert_eq!(
            m("<script>a < /script/.test(b)</script>"),
            "<script>a < /script/.test(b)</script>"
        );
    }

    #[test]
    fn json_scripts() {
        assert_eq!(
            m(
                "<script type=\"application/ld+json\">\n{ \"a\" : [ 1 , 2 ] ,\n \"b\" : \"x  y\" }\n</script>"
            ),
            "<script type=application/ld+json>{\"a\":[1,2],\"b\":\"x  y\"}</script>"
        );
    }

    #[test]
    fn doctype_and_document() {
        let doc = "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>  My   page </title>\n</head>\n<body>\n  <h1>Hi</h1>\n</body>\n</html>\n";
        assert_eq!(
            m(doc),
            "<!DOCTYPE html><html lang=en><head><meta charset=utf-8><title>My page</title></head><body><h1>Hi</h1></body></html>"
        );
    }

    #[test]
    fn svg_is_handled_with_care() {
        assert_eq!(
            m("<svg viewBox=\"0 0 1 1\">\n  <path d=\"M0 0\"/>\n  <text> a  b </text>\n</svg>"),
            "<svg viewBox=\"0 0 1 1\"><path d=\"M0 0\"/><text> a b </text></svg>"
        );
    }

    #[test]
    fn text_with_stray_angle_brackets() {
        assert_eq!(m("<p>1 < 2 and 3 > 2</p>"), "<p>1 < 2 and 3 > 2</p>");
    }

    #[test]
    fn script_content_with_closing_tag_lookalikes() {
        assert_eq!(
            m("<script>var s = '<\\/script>' ;</script>"),
            "<script>var s='<\\/script>'</script>"
        );
    }

    #[test]
    fn collapse_can_be_disabled() {
        let o = Options {
            collapse_whitespace: false,
            ..Options::default()
        };
        assert_eq!(
            minify("<p>  a  </p>\n<p>b</p>", &o),
            "<p>  a  </p>\n<p>b</p>"
        );
    }

    #[test]
    fn garbage_does_not_panic() {
        for s in [
            "<",
            "<a",
            "<a href",
            "<a href=\"",
            "</",
            "</a",
            "<!--",
            "<![CDATA[",
            "<!",
            "<?",
            "<script>",
            "<style>",
            "<p =",
            "<a b=c",
            "<svg><script>",
            "<<<>>>",
        ] {
            let _ = m(s);
        }
    }

    #[test]
    fn non_rendering_tags_keep_separating_space() {
        assert_eq!(
            m("word <script>x</script> word2"),
            "word<script>x</script> word2"
        );
        assert_eq!(m("a <style>b{c:d}</style> c"), "a<style>b{c:d}</style> c");
        assert_eq!(
            m("a <template>x</template> b"),
            "a<template> x</template> b"
        );
        assert_eq!(m("a <meta charset=x> b"), "a<meta charset=x> b");
        assert_eq!(
            m("<div> <script>x</script> </div>"),
            "<div><script>x</script></div>"
        );
    }

    #[test]
    fn comment_endings_follow_the_spec() {
        assert_eq!(m("x<!-->hello<!-- y -->z"), "xhelloz");
        assert_eq!(m("x<!--->hello<!-- y -->z"), "xhelloz");
        assert_eq!(m("<!-- a --!> visible <!-- b -->"), "visible");
    }

    #[test]
    fn style_attribute_entities() {
        assert_eq!(
            m("<p style=\"content:&apos;x&apos;\">a</p>"),
            "<p style=\"content:'x'\">a</p>"
        );
        assert_eq!(
            m("<p style=\"background:url(a?b=1&amp;c=2)\">a</p>"),
            "<p style=\"background:url(a?b=1&amp;c=2)\">a</p>"
        );
    }

    #[test]
    fn whitespace_kept_in_preformatted_contexts() {
        assert_eq!(
            m("<svg><rect/><pre> a  b</pre>"),
            "<svg><rect/><pre> a  b</pre>"
        );
        assert_eq!(
            m("<svg><foreignObject><pre> a  b</pre></foreignObject></svg>"),
            "<svg><foreignObject><pre> a  b</pre></foreignObject></svg>"
        );
        assert_eq!(
            m("<svg><text xml:space=\"preserve\"><tspan> a  b </tspan>  c</text></svg>"),
            "<svg><text xml:space=\"preserve\"><tspan> a  b </tspan>  c</text></svg>"
        );
        assert_eq!(m("<xmp> a  <b> </xmp>"), "<xmp> a  <b> </xmp>");
        assert_eq!(m("<listing> a  b</listing>"), "<listing> a  b</listing>");
    }

    #[test]
    fn safe_for_refuses_script_data_state_changes() {
        assert_eq!(safe_for("a<!--b", "script"), None);
        assert_eq!(safe_for("a</script>", "script"), None);
        assert_eq!(safe_for("alert(1)", "script"), Some("alert(1)".to_string()));
    }

    #[test]
    fn html_comment_in_script_gives_valid_output() {
        // Expected once js.rs drops `<!--` comments: the minified body.
        assert_eq!(
            m("<script><!--\nalert(1)\n//--></script>"),
            "<script>alert(1)</script>"
        );
    }
}
