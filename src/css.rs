//! CSS minifier.
//!
//! The stylesheet is walked as a list of items. An item ends at the first
//! top-level `{`, `;` or `}`: a `{` makes it a rule (selector or at-rule
//! prelude + block), anything else is a declaration or an at-rule statement.
//! That is enough to treat selectors, at-rule preludes and declaration values
//! with their own whitespace rules, and it supports native CSS nesting.

/// Options for [`minify_with`].
#[derive(Debug, Clone)]
pub struct Options {
    /// Keep `/*! ... */` comments (licenses). Default: `true`.
    pub keep_important_comments: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            keep_important_comments: true,
        }
    }
}

/// Minifies a stylesheet.
pub fn minify(src: &str) -> String {
    minify_with(src, &Options::default())
}

/// Minifies a stylesheet with explicit options.
pub fn minify_with(src: &str, opts: &Options) -> String {
    let mut m = Minifier::new(src, opts);
    m.items(false);
    m.out
}

/// Minifies the content of a `style=""` attribute (a list of declarations).
pub fn minify_declarations(src: &str) -> String {
    let opts = Options {
        keep_important_comments: false,
    };
    let mut m = Minifier::new(src, &opts);
    m.items(false);
    if m.out.ends_with(';') && !m.out.ends_with("\\;") {
        m.out.pop();
    }
    m.out
}

// ---------------------------------------------------------------------------
// Byte helpers
// ---------------------------------------------------------------------------

#[inline]
fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

#[inline]
fn is_ident_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c >= 0x80
}

#[inline]
fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 || c == b'\\'
}

#[inline]
fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first < 0xE0 {
        2
    } else if first < 0xF0 {
        3
    } else {
        4
    }
}

/// Index just after the string literal that starts at `i`.
fn skip_string(b: &[u8], mut i: usize) -> usize {
    let q = b[i];
    i += 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            c if c == q => return i + 1,
            _ => i += 1,
        }
    }
    b.len()
}

/// Index just after the `/* ... */` comment that starts at `i`.
fn skip_comment(b: &[u8], i: usize) -> usize {
    let mut j = i + 2;
    while j + 1 < b.len() {
        if b[j] == b'*' && b[j + 1] == b'/' {
            return j + 2;
        }
        j += 1;
    }
    b.len()
}

/// `b[i]` is `(`: is it the paren of a `url(` function?
fn is_url_open(b: &[u8], i: usize) -> bool {
    i >= 3 && b[i - 3..i].eq_ignore_ascii_case(b"url") && (i == 3 || !is_ident_byte(b[i - 4]))
}

/// For an unquoted `url(...)` whose content starts at `i`: returns
/// `(content_start, content_end, index_after_close_paren)`.
/// Returns `None` when the content is a quoted string.
fn unquoted_url(b: &[u8], i: usize) -> Option<(usize, usize, usize)> {
    let n = b.len();
    let mut j = i;
    while j < n && is_ws(b[j]) {
        j += 1;
    }
    if j < n && (b[j] == b'"' || b[j] == b'\'') {
        return None;
    }
    let start = j;
    while j < n && b[j] != b')' {
        if b[j] == b'\\' {
            j += 2;
        } else {
            j += 1;
        }
    }
    let j = j.min(n);
    let mut end = j;
    while end > start && is_ws(b[end - 1]) {
        end -= 1;
    }
    let next = if j < n { j + 1 } else { j };
    Some((start, end, next))
}

/// Copies the escape sequence starting at the backslash `b[i]` verbatim.
/// A hex escape swallows one trailing whitespace character, which must stay.
fn copy_escape(src: &str, b: &[u8], i: usize, out: &mut String) -> usize {
    let n = b.len();
    if i + 1 >= n {
        out.push('\\');
        return n;
    }
    let c = b[i + 1];
    let end = if c.is_ascii_hexdigit() {
        let mut j = i + 1;
        let mut count = 0;
        while j < n && count < 6 && b[j].is_ascii_hexdigit() {
            j += 1;
            count += 1;
        }
        if j < n && is_ws(b[j]) {
            if b[j] == b'\r' && j + 1 < n && b[j + 1] == b'\n' {
                j += 2;
            } else {
                j += 1;
            }
        }
        j
    } else {
        (i + 1 + utf8_len(c)).min(n)
    };
    out.push_str(&src[i..end]);
    end
}

/// Copies the character at `i` (possibly multi-byte) and returns the next index.
fn push_char(src: &str, i: usize, out: &mut String) -> usize {
    let len = utf8_len(src.as_bytes()[i]);
    let end = (i + len).min(src.len());
    out.push_str(&src[i..end]);
    end
}

fn find_top_level_colon(b: &[u8]) -> Option<usize> {
    let n = b.len();
    let mut i = 0;
    let mut depth = 0usize;
    while i < n {
        match b[i] {
            b'\\' => i += 2,
            b'"' | b'\'' => i = skip_string(b, i),
            b'/' if i + 1 < n && b[i + 1] == b'*' => i = skip_comment(b, i),
            b'(' | b'[' => {
                depth += 1;
                i += 1;
            }
            b')' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b':' if depth == 0 => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// Removes comments and trims. Used for property names and stray text.
fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i = skip_comment(b, i);
        } else if b[i] == b'\\' {
            i = copy_escape(s, b, i, &mut out);
        } else {
            i = push_char(s, i, &mut out);
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------
// Walker
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Term {
    Open,
    Semi,
    Close,
    Eof,
}

struct Minifier<'a> {
    src: &'a str,
    b: &'a [u8],
    pos: usize,
    out: String,
    opts: &'a Options,
}

impl<'a> Minifier<'a> {
    fn new(src: &'a str, opts: &'a Options) -> Self {
        Minifier {
            src,
            b: src.as_bytes(),
            pos: 0,
            out: String::with_capacity(src.len() / 2 + 16),
            opts,
        }
    }

    /// Scans the text of an item up to its top-level `{`, `;` or `}`.
    fn scan_prelude(&self, mut i: usize) -> (usize, Term) {
        let b = self.b;
        let n = b.len();
        let mut paren = 0usize;
        while i < n {
            match b[i] {
                b'\\' => i += 2,
                b'"' | b'\'' => i = skip_string(b, i),
                b'/' if i + 1 < n && b[i + 1] == b'*' => i = skip_comment(b, i),
                b'(' => {
                    if is_url_open(b, i) {
                        if let Some((_, _, next)) = unquoted_url(b, i + 1) {
                            i = next;
                            continue;
                        }
                    }
                    paren += 1;
                    i += 1;
                }
                b')' => {
                    paren = paren.saturating_sub(1);
                    i += 1;
                }
                b'[' => {
                    i += 1;
                    while i < n && b[i] != b']' {
                        match b[i] {
                            b'\\' => i += 2,
                            b'"' | b'\'' => i = skip_string(b, i),
                            _ => i += 1,
                        }
                    }
                    i += 1;
                }
                b'{' if paren == 0 => return (i, Term::Open),
                b';' if paren == 0 => return (i, Term::Semi),
                b'}' if paren == 0 => return (i, Term::Close),
                _ => i += 1,
            }
        }
        (n, Term::Eof)
    }

    fn skip_trivia(&mut self) {
        let b = self.b;
        let n = b.len();
        loop {
            if self.pos >= n {
                return;
            }
            let c = b[self.pos];
            if is_ws(c) {
                self.pos += 1;
            } else if c == b'/' && self.pos + 1 < n && b[self.pos + 1] == b'*' {
                let end = skip_comment(b, self.pos);
                if self.opts.keep_important_comments && b[self.pos..].starts_with(b"/*!") {
                    self.out.push_str(&self.src[self.pos..end]);
                }
                self.pos = end;
            } else if b[self.pos..].starts_with(b"<!--") {
                self.pos += 4;
            } else if b[self.pos..].starts_with(b"-->") {
                self.pos += 3;
            } else {
                return;
            }
        }
    }

    /// Parses items until the `}` closing the current block (not consumed) or EOF.
    fn items(&mut self, nested: bool) {
        let src = self.src;
        let b = self.b;
        let n = b.len();
        loop {
            self.skip_trivia();
            if self.pos >= n {
                return;
            }
            match b[self.pos] {
                b'}' => {
                    if nested {
                        return;
                    }
                    self.pos += 1;
                    continue;
                }
                b';' => {
                    self.pos += 1;
                    continue;
                }
                _ => {}
            }
            let start = self.pos;
            let (end, term) = self.scan_prelude(start);
            let end = end.min(n);
            let text = &src[start..end];
            match term {
                Term::Open => {
                    let mark = self.out.len();
                    if text.starts_with('@') {
                        let p = minify_at_prelude(text);
                        self.out.push_str(&p);
                    } else {
                        let p = minify_selector(text);
                        self.out.push_str(&p);
                    }
                    self.out.push('{');
                    let body = self.out.len();
                    self.pos = end + 1;
                    self.items(true);
                    if self.pos < n {
                        self.pos += 1; // the closing brace
                    }
                    if self.out.len() > body
                        && self.out.ends_with(';')
                        && !self.out.ends_with("\\;")
                    {
                        self.out.pop();
                    }
                    if self.out.len() == body {
                        // empty rule: drop it entirely
                        self.out.truncate(mark);
                    } else {
                        self.out.push('}');
                    }
                }
                Term::Semi => {
                    self.pos = end + 1;
                    self.declaration(text);
                }
                Term::Close | Term::Eof => {
                    self.pos = end;
                    self.declaration(text);
                }
            }
        }
    }

    fn declaration(&mut self, text: &str) {
        if text.starts_with('@') {
            let p = minify_at_prelude(text);
            self.out.push_str(&p);
            self.out.push(';');
            return;
        }
        match find_top_level_colon(text.as_bytes()) {
            None => {
                let t = plain(text);
                if !t.is_empty() {
                    self.out.push_str(&t);
                    self.out.push(';');
                }
            }
            Some(ci) => {
                let prop = plain(&text[..ci]);
                if prop.is_empty() {
                    return;
                }
                let custom = prop.starts_with("--");
                let prop = if custom {
                    prop
                } else {
                    prop.to_ascii_lowercase()
                };
                let raw_value = &text[ci + 1..];
                let value = if custom {
                    minify_custom_value(raw_value)
                } else {
                    minify_value(raw_value, &prop)
                };
                self.out.push_str(&prop);
                self.out.push(':');
                self.out.push_str(&value);
                self.out.push(';');
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Preludes
// ---------------------------------------------------------------------------

/// Selector (rule prelude): whitespace around combinators and commas goes away,
/// descendant combinators stay.
fn minify_selector(text: &str) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    let mut pending = false;
    while i < n {
        let c = b[i];
        if is_ws(c) {
            pending = true;
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i = skip_comment(b, i);
            pending = true;
            continue;
        }
        if pending {
            let drop = match out.as_bytes().last() {
                None => true,
                Some(&l) => matches!(l, b'>' | b'+' | b'~' | b',' | b'('),
            } || matches!(c, b'>' | b'+' | b'~' | b',' | b')');
            if !drop {
                out.push(' ');
            }
            pending = false;
        }
        match c {
            b'"' | b'\'' => {
                let e = skip_string(b, i).min(n);
                out.push_str(&text[i..e]);
                i = e;
            }
            b'[' => {
                let s = i;
                i += 1;
                while i < n && b[i] != b']' {
                    match b[i] {
                        b'\\' => i += 2,
                        b'"' | b'\'' => i = skip_string(b, i),
                        _ => i += 1,
                    }
                }
                i = (i + 1).min(n);
                out.push_str(&text[s..i]);
            }
            b'\\' => i = copy_escape(text, b, i, &mut out),
            _ => i = push_char(text, i, &mut out),
        }
    }
    out
}

/// At-rule prelude (`@media ...`, `@import ...`): collapse whitespace and drop
/// it around commas, inside parentheses and around the colon of a feature.
fn minify_at_prelude(text: &str) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    let mut pending = false;
    let mut depth = 0usize;
    while i < n {
        let c = b[i];
        if is_ws(c) {
            pending = true;
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i = skip_comment(b, i);
            pending = true;
            continue;
        }
        if pending {
            let drop = match out.as_bytes().last() {
                None => true,
                Some(&l) => l == b',' || l == b'(' || (l == b':' && depth > 0),
            } || c == b','
                || c == b')'
                || (c == b':' && depth > 0);
            if !drop {
                out.push(' ');
            }
            pending = false;
        }
        match c {
            b'"' | b'\'' => {
                let e = skip_string(b, i).min(n);
                out.push_str(&text[i..e]);
                i = e;
            }
            b'(' => {
                if is_url_open(b, i) {
                    if let Some((s, e, next)) = unquoted_url(b, i + 1) {
                        out.push('(');
                        out.push_str(&text[s..e]);
                        out.push(')');
                        i = next;
                        continue;
                    }
                }
                depth += 1;
                out.push('(');
                i += 1;
            }
            b')' => {
                depth = depth.saturating_sub(1);
                out.push(')');
                i += 1;
            }
            b'\\' => i = copy_escape(text, b, i, &mut out),
            _ => i = push_char(text, i, &mut out),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------

const MATH_FUNCTIONS: &[&str] = &[
    "calc",
    "-webkit-calc",
    "-moz-calc",
    "min",
    "max",
    "clamp",
    "round",
    "mod",
    "rem",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "pow",
    "sqrt",
    "hypot",
    "log",
    "exp",
    "abs",
    "sign",
];

const LENGTH_UNITS: &[&str] = &[
    "px", "em", "rem", "ex", "rex", "cap", "rcap", "ch", "rch", "ic", "ric", "lh", "rlh", "vw",
    "vh", "vi", "vb", "vmin", "vmax", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "cqw", "cqh",
    "cqi", "cqb", "cqmin", "cqmax", "cm", "mm", "q", "in", "pt", "pc",
];

/// Value of a custom property: nearly raw, only comments and whitespace runs go.
fn minify_custom_value(v: &str) -> String {
    let b = v.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    let mut pending = false;
    while i < n {
        let c = b[i];
        if is_ws(c) {
            pending = true;
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i = skip_comment(b, i);
            pending = true;
            continue;
        }
        if pending && !out.is_empty() {
            out.push(' ');
        }
        pending = false;
        match c {
            b'"' | b'\'' => {
                let e = skip_string(b, i).min(n);
                out.push_str(&v[i..e]);
                i = e;
            }
            b'(' if is_url_open(b, i) => {
                if let Some((s, e, next)) = unquoted_url(b, i + 1) {
                    out.push('(');
                    out.push_str(&v[s..e]);
                    out.push(')');
                    i = next;
                } else {
                    out.push('(');
                    i += 1;
                }
            }
            b'\\' => i = copy_escape(v, b, i, &mut out),
            _ => i = push_char(v, i, &mut out),
        }
    }
    if out.is_empty() && pending {
        // `--x: ;` is a value made of one space, not an empty value.
        out.push(' ');
    }
    out
}

fn minify_value(v: &str, prop: &str) -> String {
    let b = v.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    let mut pending = false;
    // One entry per open parenthesis: are we inside a math function?
    let mut math: Vec<bool> = Vec::new();
    let keep_zero_unit = prop.contains("flex");
    let keep_hex = prop.contains("filter");

    while i < n {
        let c = b[i];
        if is_ws(c) {
            pending = true;
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i = skip_comment(b, i);
            pending = true;
            continue;
        }
        if pending {
            let drop = match out.as_bytes().last() {
                None => true,
                Some(&l) => matches!(l, b',' | b'(' | b'/' | b'!'),
            } || matches!(c, b',' | b')' | b'/' | b'!');
            if !drop {
                out.push(' ');
            }
            pending = false;
        }
        let in_math = math.last().copied().unwrap_or(false);
        let next = if i + 1 < n { b[i + 1] } else { 0 };
        let next2 = if i + 2 < n { b[i + 2] } else { 0 };

        let starts_number = c.is_ascii_digit()
            || (c == b'.' && next.is_ascii_digit())
            || ((c == b'+' || c == b'-')
                && (next.is_ascii_digit() || (next == b'.' && next2.is_ascii_digit())));

        if c == b'"' || c == b'\'' {
            let e = skip_string(b, i).min(n);
            out.push_str(&v[i..e]);
            i = e;
        } else if c == b'(' {
            math.push(in_math);
            out.push('(');
            i += 1;
        } else if c == b')' {
            math.pop();
            out.push(')');
            i += 1;
        } else if c == b'#' {
            let s = i;
            i += 1;
            while i < n
                && (b[i].is_ascii_alphanumeric() || b[i] == b'-' || b[i] == b'_' || b[i] >= 0x80)
            {
                i += 1;
            }
            let hash = &v[s + 1..i];
            let hex =
                matches!(hash.len(), 3 | 4 | 6 | 8) && hash.bytes().all(|x| x.is_ascii_hexdigit());
            if hex && !keep_hex {
                out.push('#');
                out.push_str(&shorten_hex(hash));
            } else {
                out.push_str(&v[s..i]);
            }
        } else if starts_number {
            i = number(v, b, i, in_math, keep_zero_unit, &mut out);
        } else if is_ident_start(c) || (c == b'-' && (is_ident_start(next) || next == b'-')) {
            let out_start = out.len();
            let start = i;
            let mut run = i;
            while i < n {
                if b[i] == b'\\' {
                    out.push_str(&v[run..i]);
                    i = copy_escape(v, b, i, &mut out);
                    run = i;
                } else if is_ident_byte(b[i]) {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push_str(&v[run..i]);
            let _ = start;
            if i < n
                && b[i] == b'+'
                && out.len() - out_start == 1
                && (out.ends_with('u') || out.ends_with('U'))
            {
                // unicode-range: U+0025-00FF, U+4??, keep as is.
                while i < n && !is_ws(b[i]) && b[i] != b',' {
                    i = push_char(v, i, &mut out);
                }
            } else if i < n && b[i] == b'(' {
                let name = out[out_start..].to_ascii_lowercase();
                if name == "url" {
                    i = url_function(v, b, i, &mut out, &mut math, in_math);
                } else {
                    // `var()` and `env()` fallbacks are substituted as is, possibly
                    // inside a calc(): `0px` must not become `0` there.
                    math.push(
                        in_math
                            || MATH_FUNCTIONS.contains(&name.as_str())
                            || name == "var"
                            || name == "env",
                    );
                    out.push('(');
                    i += 1;
                }
            }
        } else {
            // Any other punctuation: , / ! = : etc.
            i = push_char(v, i, &mut out);
        }
    }
    out
}

/// `b[i]` is the `(` of `url(`. Emits the call, unquoting simple strings.
fn url_function(
    v: &str,
    b: &[u8],
    i: usize,
    out: &mut String,
    math: &mut Vec<bool>,
    in_math: bool,
) -> usize {
    let n = b.len();
    if let Some((s, e, next)) = unquoted_url(b, i + 1) {
        out.push('(');
        out.push_str(&v[s..e]);
        out.push(')');
        return next;
    }
    // Quoted: try to drop the quotes.
    let mut q = i + 1;
    while q < n && is_ws(b[q]) {
        q += 1;
    }
    let str_end = skip_string(b, q);
    let closed = str_end >= q + 2 && b[str_end - 1] == b[q];
    let mut after = str_end;
    while after < n && is_ws(b[after]) {
        after += 1;
    }
    if closed && after < n && b[after] == b')' {
        let content = &v[q + 1..str_end - 1];
        let simple = !content.is_empty()
            && content
                .bytes()
                .all(|x| x > 0x20 && x != 0x7f && !matches!(x, b'"' | b'\'' | b'(' | b')' | b'\\'));
        if simple {
            out.push('(');
            out.push_str(content);
            out.push(')');
            return after + 1;
        }
    }
    math.push(in_math);
    out.push('(');
    i + 1
}

/// Parses and re-serializes the number that starts at `i`. Returns the new index.
fn number(
    v: &str,
    b: &[u8],
    mut i: usize,
    in_math: bool,
    keep_zero_unit: bool,
    out: &mut String,
) -> usize {
    let n = b.len();
    let sign = if b[i] == b'+' || b[i] == b'-' {
        let s = b[i];
        i += 1;
        Some(s)
    } else {
        None
    };
    let int_start = i;
    while i < n && b[i].is_ascii_digit() {
        i += 1;
    }
    let int = &v[int_start..i];
    let mut frac = "";
    if i + 1 < n && b[i] == b'.' && b[i + 1].is_ascii_digit() {
        i += 1;
        let fs = i;
        while i < n && b[i].is_ascii_digit() {
            i += 1;
        }
        frac = &v[fs..i];
    }
    let mut exp = "";
    if i < n && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < n && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if j < n && b[j].is_ascii_digit() {
            while j < n && b[j].is_ascii_digit() {
                j += 1;
            }
            exp = &v[i..j];
            i = j;
        }
    }
    let unit_start = i;
    if i < n && b[i] == b'%' {
        i += 1;
    } else {
        while i < n && (is_ident_byte(b[i]) || b[i] == b'\\') {
            i += 1;
        }
    }
    let unit = &v[unit_start..i];

    let int_t = int.trim_start_matches('0');
    let frac_t = frac.trim_end_matches('0');
    let zero = int_t.is_empty() && frac_t.is_empty();

    if zero {
        out.push('0');
        let drop_unit = !unit.is_empty()
            && !in_math
            && !keep_zero_unit
            && LENGTH_UNITS.contains(&unit.to_ascii_lowercase().as_str());
        if !drop_unit {
            out.push_str(unit);
        }
        return i;
    }
    if let Some(s) = sign {
        out.push(s as char);
    }
    out.push_str(int_t);
    if !frac_t.is_empty() {
        out.push('.');
        out.push_str(frac_t);
    }
    if !exp.is_empty() {
        out.push('e');
        out.push_str(&exp[1..]);
    }
    out.push_str(unit);
    i
}

fn shorten_hex(h: &str) -> String {
    let h = h.to_ascii_lowercase();
    let b = h.as_bytes();
    let pairs = |n: usize| (0..n).all(|k| b[2 * k] == b[2 * k + 1]);
    match b.len() {
        6 if pairs(3) => format!("{}{}{}", b[0] as char, b[2] as char, b[4] as char),
        8 if pairs(4) => format!(
            "{}{}{}{}",
            b[0] as char, b[2] as char, b[4] as char, b[6] as char
        ),
        _ => h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> String {
        minify(s)
    }

    #[test]
    fn basic_rules() {
        assert_eq!(m("a { color : red ; }"), "a{color:red}");
        assert_eq!(
            m("a,\n b  >  c ~ d + e { margin : 0 auto }"),
            "a,b>c~d+e{margin:0 auto}"
        );
    }

    #[test]
    fn comments() {
        assert_eq!(
            m("/* c */ a /* x */ { /* y */ color: red /* z */; }"),
            "a{color:red}"
        );
        assert_eq!(m("/*! license */ a{b:c}"), "/*! license */a{b:c}");
    }

    #[test]
    fn descendant_pseudo_is_kept() {
        assert_eq!(m("a :hover { x: y }"), "a :hover{x:y}");
        assert_eq!(m("a:hover b { x: y }"), "a:hover b{x:y}");
        assert_eq!(m(":is( a , b ) c{x:y}"), ":is(a,b) c{x:y}");
    }

    #[test]
    fn numbers_and_units() {
        assert_eq!(
            m("a{margin:0px 0.50em -0.5px 1.0px 00.5rem}"),
            "a{margin:0 .5em -.5px 1px .5rem}"
        );
        assert_eq!(
            m("a{top:0%;transition:0s;width:0.0px}"),
            "a{top:0%;transition:0s;width:0}"
        );
        assert_eq!(m("a{flex:1 1 0px}"), "a{flex:1 1 0px}");
        assert_eq!(m("a{width:calc(0px + 1em)}"), "a{width:calc(0px + 1em)}");
        assert_eq!(
            m("a{width:calc( 100% - (2 * 10px) )}"),
            "a{width:calc(100% - (2 * 10px))}"
        );
    }

    #[test]
    fn var_fallbacks_keep_units() {
        assert_eq!(m("a{margin:var(--a, 0px)}"), "a{margin:var(--a,0px)}");
        assert_eq!(
            m("a{padding-top:env(safe-area-inset-top, 0px)}"),
            "a{padding-top:env(safe-area-inset-top,0px)}"
        );
        assert_eq!(
            m("a{width:calc(var(--a, 0px) + 1px)}"),
            "a{width:calc(var(--a,0px) + 1px)}"
        );
        assert_eq!(m("a{opacity:var(--o, 0.50)}"), "a{opacity:var(--o,.5)}");
    }

    #[test]
    fn math_keeps_operator_spaces() {
        assert_eq!(m("a{width:calc(1px+2px)}"), "a{width:calc(1px+2px)}");
        assert_eq!(m("a{width:calc(1px + 2px)}"), "a{width:calc(1px + 2px)}");
        assert_eq!(
            m("a{width:min(10px , 5vw - 1px)}"),
            "a{width:min(10px,5vw - 1px)}"
        );
    }

    #[test]
    fn colors() {
        assert_eq!(
            m("a{color:#FFFFFF;background:#aabbccdd;border-color:#123456}"),
            "a{color:#fff;background:#abcd;border-color:#123456}"
        );
        assert_eq!(
            m("a{filter:progid:DXImageTransform.Microsoft.gradient(startColorstr=#80FFFFFF)}"),
            "a{filter:progid:DXImageTransform.Microsoft.gradient(startColorstr=#80FFFFFF)}"
        );
    }

    #[test]
    fn urls_and_strings() {
        assert_eq!(
            m("a{background:url( 'a.png' )}"),
            "a{background:url(a.png)}"
        );
        assert_eq!(
            m("a{background:url(\"a b.png\")}"),
            "a{background:url(\"a b.png\")}"
        );
        assert_eq!(
            m("a{background:url(  data:image/png;base64,AA==  )}"),
            "a{background:url(data:image/png;base64,AA==)}"
        );
        assert_eq!(
            m("a::before{content:\"  a  ;  }\"}"),
            "a::before{content:\"  a  ;  }\"}"
        );
    }

    #[test]
    fn important_and_commas() {
        assert_eq!(
            m("a{color:red ! important;font-family:a , b ,c}"),
            "a{color:red!important;font-family:a,b,c}"
        );
    }

    #[test]
    fn at_rules() {
        assert_eq!(
            m("@media screen and (min-width : 100px) , print { a { b : c } }"),
            "@media screen and (min-width:100px),print{a{b:c}}"
        );
        assert_eq!(
            m("@charset \"utf-8\" ;\n@import url( a.css ) screen ;"),
            "@charset \"utf-8\";@import url(a.css) screen;"
        );
        assert_eq!(
            m("@font-face { font-family : x ; src : url(a.woff2) format( 'woff2' ) }"),
            "@font-face{font-family:x;src:url(a.woff2) format('woff2')}"
        );
        assert_eq!(
            m("@keyframes k { from { a : 0px } 50.0% { a : 1 } to { a : 2 } }"),
            "@keyframes k{from{a:0}50.0%{a:1}to{a:2}}"
        );
    }

    #[test]
    fn empty_rules_are_dropped() {
        assert_eq!(m("a{} b{c:d} @media print{ e{} }"), "b{c:d}");
    }

    #[test]
    fn nesting() {
        assert_eq!(
            m("a { b : c ; & > d { e : f } &:hover { g : h } }"),
            "a{b:c;&>d{e:f}&:hover{g:h}}"
        );
    }

    #[test]
    fn custom_properties_untouched() {
        assert_eq!(
            m(":root{--a:  0px  ;--b : #FFFFFF; --c:{x:y}}"),
            ":root{--a:0px;--b:#FFFFFF;--c:{x:y}}"
        );
        assert_eq!(m("a{--x: ;}"), "a{--x: }");
    }

    #[test]
    fn escapes_and_unicode() {
        assert_eq!(m(".\\31 23 { a : b }"), ".\\31 23{a:b}");
        assert_eq!(m(".é > .ü { content : \"é\" }"), ".é>.ü{content:\"é\"}");
        assert_eq!(
            m("a{unicode-range:U+0025-00FF , u+4??}"),
            "a{unicode-range:U+0025-00FF,u+4??}"
        );
    }

    #[test]
    fn attribute_selectors() {
        assert_eq!(
            m("a[ href = \"x y\" ] > b[c^='d'] { e : f }"),
            "a[ href = \"x y\" ]>b[c^='d']{e:f}"
        );
    }

    #[test]
    fn declarations_only() {
        assert_eq!(
            minify_declarations(" color : red ; margin : 0px ; "),
            "color:red;margin:0"
        );
    }

    #[test]
    fn hacks_survive() {
        assert_eq!(
            m("a{*zoom:1;_height:1px;width:100px\\9;filter:alpha(opacity=50)}"),
            "a{*zoom:1;_height:1px;width:100px\\9;filter:alpha(opacity=50)}"
        );
    }

    #[test]
    fn broken_input_does_not_panic() {
        for s in [
            "a{",
            "a{b:",
            "}}}",
            "a{b:c",
            "/* open",
            "a{b:\"x",
            "a{b:url(",
            "@media",
            "a{b:c;;;}",
            "[",
            "\\",
        ] {
            let _ = m(s);
        }
    }
}
