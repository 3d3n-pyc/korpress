//! JavaScript minifier.
//!
//! This is a *token* minifier: no AST, no renaming. It removes comments and
//! whitespace, and keeps the line breaks that automatic semicolon insertion
//! (ASI) needs. The hard parts, and how they are handled:
//!
//! * **Regex or division?** Decided from the previous significant token. `)`
//!   and `}` are disambiguated with a small stack that remembers what each
//!   `(` and `{` belonged to (`if (...)`, a function, a block, an object...).
//! * **Line breaks.** A line break can be dropped when it cannot trigger ASI:
//!   the previous token cannot end a statement, or the next one cannot start
//!   one. Otherwise it is kept. Whenever the classification is unsure it errs
//!   on the side of keeping the break, never on dropping it.
//! * **Template literals** are copied verbatim, `${...}` included.

use crate::error::{Error, Result};

/// Options for [`minify_with`].
#[derive(Debug, Clone)]
pub struct Options {
    /// Keep `/*! ... */` and `@license` / `@preserve` comments. Default: `true`.
    pub keep_important_comments: bool,
    /// Drop the very last `;` of the script. Off by default: that `;` protects
    /// the file when it gets concatenated with another one. Safe for inline
    /// `<script>` elements, which are parsed on their own.
    pub drop_final_semicolon: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            keep_important_comments: true,
            drop_final_semicolon: false,
        }
    }
}

/// Minifies a script.
///
/// # Errors
///
/// Returns an [`Error`] on an unterminated string, comment, template literal
/// or regular expression.
pub fn minify(src: &str) -> Result<String> {
    minify_with(src, &Options::default())
}

/// Minifies a script with explicit options.
///
/// # Errors
///
/// Returns an [`Error`] on an unterminated string, comment, template literal
/// or regular expression.
pub fn minify_with(src: &str, opts: &Options) -> Result<String> {
    let mut m = Minifier::new(src, opts);
    m.run()?;
    Ok(m.out)
}

/// Start and end offsets of every token, for tests and debugging.
#[doc(hidden)]
#[must_use]
pub fn debug_tokens(src: &str) -> (Vec<(usize, usize)>, Option<Error>) {
    let opts = Options::default();
    let mut m = Minifier::new(src, &opts);
    m.trace = Some(Vec::new());
    let err = m.run().err();
    (m.trace.unwrap_or_default(), err)
}

// ---------------------------------------------------------------------------
// Token classification
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Word,
    Num,
    Str,
    Template,
    Regex,
    Punct,
}

/// What a line break after a token means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Nl {
    /// The token cannot end a statement: the break can always go.
    Never,
    /// The break goes unless the next token could start a new statement.
    Maybe,
    /// Restricted production (`return`, `break`...): the break always stays.
    Always,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Paren {
    /// `if (`, `for (`, `while (`...
    Control,
    /// parameters of a function; `true` when it is a declaration.
    Fn(bool),
    Other,
}

#[derive(Clone, Copy, Debug)]
#[allow(clippy::struct_excessive_bools)]
struct Brace {
    /// A `}` that closes this brace completes a statement.
    ends_stmt: bool,
    /// What is inside are statements (blocks, function bodies).
    stmt_ctx: bool,
    /// Automatic semicolon insertion can happen inside (statements, class members).
    asi: bool,
    /// The body of an arrow function: a `}` here is never followed by a division.
    arrow: bool,
}

#[derive(Clone, Copy, Debug)]
#[allow(clippy::struct_excessive_bools)]
struct Prev {
    kind: Kind,
    start: usize,
    end: usize,
    nl: Nl,
    regex_ok: bool,
    paren: Option<Paren>,
    closed: Option<Brace>,
    stmt_start: bool,
    dot_before: bool,
    /// A `:` that ends a label or a `case` / `default` (not `?:` or a property).
    label: bool,
}

/// Deepest `${ `${ ... }` }` nesting accepted (the scan is recursive).
const MAX_TEMPLATE_DEPTH: usize = 1000;

/// Keywords after which a `/` starts a regular expression.
const REGEX_KEYWORDS: &[&str] = &[
    "return",
    "typeof",
    "instanceof",
    "in",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
    "of",
    "extends",
    "default",
];

/// Keywords that cannot end a statement or an expression.
const NEVER_END: &[&str] = &[
    "else",
    "do",
    "try",
    "finally",
    "typeof",
    "instanceof",
    "in",
    "void",
    "delete",
    "new",
    "case",
    "extends",
    "var",
    "const",
    "function",
    "class",
    "if",
    "for",
    "while",
    "switch",
    "with",
    "catch",
    "export",
    "import",
    "default",
];

/// Keywords that bind to what follows on the same line.
const RESTRICTED: &[&str] = &["return", "break", "continue", "throw", "yield", "async"];

/// Words that cannot end an expression, so a `{` after them is not a new block.
fn is_keyword_like(w: &str) -> bool {
    REGEX_KEYWORDS.contains(&w)
        || NEVER_END.contains(&w)
        || RESTRICTED.contains(&w)
        || matches!(w, "static" | "get" | "set")
}

const CONTROL_KEYWORDS: &[&str] = &["if", "for", "while", "switch", "with", "catch"];

#[inline]
fn is_word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b'\\' | b'#') || c >= 0x80
}

#[inline]
fn is_word_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || matches!(c, b'_' | b'$' | b'\\') || c >= 0x80
}

fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\u{a0}' | '\u{feff}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

struct Gap {
    newline: bool,
    comments: Vec<(usize, usize)>,
}

struct Minifier<'a> {
    src: &'a str,
    b: &'a [u8],
    pos: usize,
    out: String,
    opts: &'a Options,
    prev: Option<Prev>,
    parens: Vec<Paren>,
    braces: Vec<Brace>,
    /// One entry per open `(`, `[` or `{`: can ASI happen directly inside it?
    asi_ctx: Vec<bool>,
    pending_fn: Option<bool>,
    pending_class: Option<bool>,
    /// (output length right after a `;`, may it be dropped before a `}`)
    last_semi: Option<(usize, bool)>,
    /// Token trace, only filled by [`debug_tokens`].
    trace: Option<Vec<(usize, usize)>>,
    /// Was there a line break before the token being emitted?
    nl_before: bool,
    /// One entry per open bracket level: pending `?` waiting for their `:`.
    ternary: Vec<u32>,
}

impl<'a> Minifier<'a> {
    fn new(src: &'a str, opts: &'a Options) -> Self {
        Minifier {
            src,
            b: src.as_bytes(),
            pos: 0,
            out: String::with_capacity(src.len() / 2 + 16),
            opts,
            prev: None,
            parens: Vec::new(),
            braces: Vec::new(),
            asi_ctx: Vec::new(),
            pending_fn: None,
            pending_class: None,
            last_semi: None,
            trace: None,
            nl_before: false,
            ternary: vec![0],
        }
    }

    fn err(&self, pos: usize, msg: &str) -> Error {
        Error::at(self.src, pos, msg)
    }

    fn run(&mut self) -> Result<()> {
        let n = self.b.len();
        if self.b.starts_with(b"#!") {
            let mut e = 0;
            while e < n && self.b[e] != b'\n' && self.b[e] != b'\r' {
                e += 1;
            }
            self.out.push_str(&self.src[..e]);
            self.out.push('\n');
            self.pos = e;
        }
        loop {
            let gap = self.skip_gap()?;
            if self.pos >= n {
                self.flush_comments(&gap);
                break;
            }
            let regex_ok = self.prev.is_none_or(|p| p.regex_ok);
            let start = self.pos;
            let (kind, end) = self.lex(regex_ok)?;
            self.pos = end;
            self.token(kind, start, end, &gap);
        }
        if self.opts.drop_final_semicolon {
            self.drop_removable_semi();
        }
        Ok(())
    }

    // -- whitespace and comments ------------------------------------------

    fn skip_gap(&mut self) -> Result<Gap> {
        let b = self.b;
        let n = b.len();
        let mut newline = false;
        let mut comments = Vec::new();
        while self.pos < n {
            match b[self.pos] {
                b' ' | b'\t' | 0x0b | 0x0c => self.pos += 1,
                b'\n' | b'\r' => {
                    newline = true;
                    self.pos += 1;
                }
                b'/' if self.pos + 1 < n && b[self.pos + 1] == b'/' => self.skip_line_comment(),
                // Annex B HTML-like comments: `<!--` anywhere, `-->` at a line start.
                b'<' if b[self.pos..].starts_with(b"<!--") => self.skip_line_comment(),
                b'-' if (newline || self.prev.is_none()) && b[self.pos..].starts_with(b"-->") => {
                    self.skip_line_comment();
                }
                b'/' if self.pos + 1 < n && b[self.pos + 1] == b'*' => {
                    let start = self.pos;
                    let mut j = start + 2;
                    let mut end = None;
                    while j + 1 < n {
                        if b[j] == b'*' && b[j + 1] == b'/' {
                            end = Some(j + 2);
                            break;
                        }
                        j += 1;
                    }
                    let end = end.ok_or_else(|| self.err(start, "unterminated comment"))?;
                    let body = &self.src[start..end];
                    if body.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
                        newline = true;
                    }
                    if self.opts.keep_important_comments
                        && (body.starts_with("/*!")
                            || body.contains("@license")
                            || body.contains("@preserve"))
                    {
                        comments.push((start, end));
                    }
                    self.pos = end;
                }
                c if c >= 0x80 => {
                    let ch = self.src[self.pos..].chars().next().unwrap();
                    if ch == '\u{2028}' || ch == '\u{2029}' {
                        newline = true;
                        self.pos += ch.len_utf8();
                    } else if is_unicode_space(ch) {
                        self.pos += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        Ok(Gap { newline, comments })
    }

    /// Skips to the end of the current line (a single-line comment body).
    fn skip_line_comment(&mut self) {
        let b = self.b;
        let n = b.len();
        while self.pos < n && b[self.pos] != b'\n' && b[self.pos] != b'\r' {
            if b[self.pos] == 0xE2
                && self.pos + 2 < n
                && b[self.pos + 1] == 0x80
                && (b[self.pos + 2] == 0xA8 || b[self.pos + 2] == 0xA9)
            {
                break;
            }
            self.pos += 1;
        }
    }

    /// Writes the license comments found in a gap. They are only kept when
    /// they sit on their own line(s), where adding a break changes nothing.
    fn flush_comments(&mut self, gap: &Gap) {
        if gap.comments.is_empty() || !(gap.newline || self.out.is_empty()) {
            return;
        }
        for &(s, e) in &gap.comments {
            if !self.out.is_empty() && !self.out.ends_with('\n') {
                self.out.push('\n');
            }
            self.out.push_str(&self.src[s..e]);
            self.out.push('\n');
        }
    }

    // -- lexing ----------------------------------------------------------

    fn lex(&self, regex_ok: bool) -> Result<(Kind, usize)> {
        let b = self.b;
        let n = b.len();
        let i = self.pos;
        let c = b[i];
        if is_word_start(c) || (c == b'#' && i + 1 < n && is_word_start(b[i + 1])) {
            return Ok((Kind::Word, self.lex_word(i)));
        }
        if c.is_ascii_digit() || (c == b'.' && i + 1 < n && b[i + 1].is_ascii_digit()) {
            return Ok((Kind::Num, self.lex_number(i)));
        }
        match c {
            b'"' | b'\'' => Ok((Kind::Str, self.lex_string(i)?)),
            b'`' => Ok((Kind::Template, self.scan_template(i)?)),
            b'/' if regex_ok => Ok((Kind::Regex, self.lex_regex(i)?)),
            _ => Ok((Kind::Punct, i + self.punct_len(i))),
        }
    }

    fn lex_word(&self, mut i: usize) -> usize {
        let b = self.b;
        let n = b.len();
        let start = i;
        if b[i] == b'#' {
            i += 1;
        }
        while i < n {
            let c = b[i];
            if c == b'\\' {
                i += 1;
                if i < n && b[i] == b'u' {
                    i += 1;
                    if i < n && b[i] == b'{' {
                        while i < n && b[i] != b'}' {
                            i += 1;
                        }
                        i = (i + 1).min(n);
                    }
                }
            } else if c.is_ascii_alphanumeric() || c == b'_' || c == b'$' {
                i += 1;
            } else if c >= 0x80 {
                let ch = self.src[i..].chars().next().unwrap();
                if ch == '\u{2028}' || ch == '\u{2029}' || is_unicode_space(ch) {
                    break;
                }
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        if i == start {
            // never stall on a character that is neither a word nor a space
            i += self.src[i..].chars().next().map_or(1, char::len_utf8);
        }
        i
    }

    fn lex_number(&self, mut i: usize) -> usize {
        let b = self.b;
        let n = b.len();
        if b[i] == b'0' && i + 1 < n && matches!(b[i + 1], b'x' | b'X' | b'o' | b'O' | b'b' | b'B')
        {
            i += 2;
            while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            return i;
        }
        while i < n && (b[i].is_ascii_digit() || b[i] == b'_') {
            i += 1;
        }
        if i < n && b[i] == b'.' {
            i += 1;
            while i < n && (b[i].is_ascii_digit() || b[i] == b'_') {
                i += 1;
            }
        }
        if i < n && (b[i] == b'e' || b[i] == b'E') {
            let mut j = i + 1;
            if j < n && (b[j] == b'+' || b[j] == b'-') {
                j += 1;
            }
            if j < n && b[j].is_ascii_digit() {
                while j < n && (b[j].is_ascii_digit() || b[j] == b'_') {
                    j += 1;
                }
                i = j;
            }
        }
        if i < n && b[i] == b'n' {
            i += 1;
        }
        i
    }

    fn lex_string(&self, start: usize) -> Result<usize> {
        let bytes = self.b;
        let len = bytes.len();
        let quote = bytes[start];
        let mut pos = start + 1;
        loop {
            if pos >= len {
                return Err(self.err(start, "unterminated string"));
            }
            match bytes[pos] {
                b'\\' => {
                    pos += 1;
                    if pos + 1 < len && bytes[pos] == b'\r' && bytes[pos + 1] == b'\n' {
                        pos += 2;
                    } else {
                        pos += 1;
                    }
                }
                byte if byte == quote => return Ok(pos + 1),
                b'\n' | b'\r' => return Err(self.err(start, "unterminated string")),
                _ => pos += 1,
            }
        }
    }

    fn scan_template(&self, start: usize) -> Result<usize> {
        self.scan_template_at(start, 0)
    }

    /// Scans a template literal nested `depth` levels deep.
    fn scan_template_at(&self, start: usize, depth: usize) -> Result<usize> {
        if depth > MAX_TEMPLATE_DEPTH {
            return Err(self.err(start, "template literals nested too deep"));
        }
        let b = self.b;
        let n = b.len();
        let mut i = start + 1;
        loop {
            if i >= n {
                return Err(self.err(start, "unterminated template literal"));
            }
            match b[i] {
                b'\\' => i += 2,
                b'`' => return Ok(i + 1),
                b'$' if i + 1 < n && b[i + 1] == b'{' => {
                    i = self.scan_template_expr(i + 2, start, depth)?;
                }
                _ => i += 1,
            }
        }
    }

    /// Scans a `${ ... }` expression; `pos` is just after `${`. The expression is
    /// tokenized (it may hold regexes, strings, nested templates) so that a
    /// quote or a brace inside a regex does not fool the scan.
    fn scan_template_expr(
        &self,
        mut pos: usize,
        tpl_start: usize,
        tpl_depth: usize,
    ) -> Result<usize> {
        let bytes = self.b;
        let len = bytes.len();
        let mut depth = 1usize;
        let mut regex_ok = true;
        loop {
            if pos >= len {
                return Err(self.err(tpl_start, "unterminated template literal"));
            }
            let cur = bytes[pos];
            if matches!(cur, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
                pos += 1;
            } else if cur == b'/' && pos + 1 < len && bytes[pos + 1] == b'/' {
                while pos < len && bytes[pos] != b'\n' {
                    pos += 1;
                }
            } else if cur == b'/' && pos + 1 < len && bytes[pos + 1] == b'*' {
                pos += 2;
                while pos + 1 < len && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                    pos += 1;
                }
                pos += 2;
            } else if cur >= 0x80
                && self.src[pos..]
                    .chars()
                    .next()
                    .is_some_and(|ch| is_unicode_space(ch) || ch == '\u{2028}' || ch == '\u{2029}')
            {
                pos += self.src[pos..].chars().next().map_or(1, char::len_utf8);
            } else if is_word_start(cur)
                || (cur == b'#' && pos + 1 < len && is_word_start(bytes[pos + 1]))
            {
                let word_end = self.lex_word(pos);
                regex_ok = REGEX_KEYWORDS.contains(&&self.src[pos..word_end]);
                pos = word_end;
            } else if cur.is_ascii_digit()
                || (cur == b'.' && pos + 1 < len && bytes[pos + 1].is_ascii_digit())
            {
                pos = self.lex_number(pos);
                regex_ok = false;
            } else if cur == b'"' || cur == b'\'' {
                pos = self.lex_string(pos)?;
                regex_ok = false;
            } else if cur == b'`' {
                pos = self.scan_template_at(pos, tpl_depth + 1)?;
                regex_ok = false;
            } else if cur == b'/' && regex_ok {
                pos = self.lex_regex(pos)?;
                regex_ok = false;
            } else {
                let tok_len = self.punct_len(pos);
                match &self.src[pos..pos + tok_len] {
                    "{" => {
                        depth += 1;
                        regex_ok = true;
                    }
                    "}" => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(pos + 1);
                        }
                        regex_ok = false;
                    }
                    ")" | "]" | "++" | "--" => regex_ok = false,
                    _ => regex_ok = true,
                }
                pos += tok_len;
            }
        }
    }

    fn lex_regex(&self, start: usize) -> Result<usize> {
        let b = self.b;
        let n = b.len();
        let mut i = start + 1;
        let mut in_class = false;
        loop {
            if i >= n {
                return Err(self.err(start, "unterminated regular expression"));
            }
            match b[i] {
                b'\\' => i += 2,
                b'[' => {
                    in_class = true;
                    i += 1;
                }
                b']' => {
                    in_class = false;
                    i += 1;
                }
                b'/' if !in_class => {
                    i += 1;
                    break;
                }
                b'\n' | b'\r' => return Err(self.err(start, "unterminated regular expression")),
                _ => i += 1,
            }
        }
        while i < n && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$') {
            i += 1;
        }
        Ok(i)
    }

    fn punct_len(&self, i: usize) -> usize {
        const P4: &[&[u8]] = &[b">>>="];
        const P3: &[&[u8]] = &[
            b"...", b"===", b"!==", b"**=", b"<<=", b">>=", b">>>", b"&&=", b"||=", b"??=",
        ];
        const P2: &[&[u8]] = &[
            b"=>", b"==", b"!=", b"<=", b">=", b"&&", b"||", b"??", b"?.", b"++", b"--", b"+=",
            b"-=", b"*=", b"/=", b"%=", b"&=", b"|=", b"^=", b"<<", b">>", b"**",
        ];
        let rest = &self.b[i..];
        if P4.iter().any(|p| rest.starts_with(p)) {
            return 4;
        }
        if P3.iter().any(|p| rest.starts_with(p)) {
            return 3;
        }
        for p in P2 {
            if rest.starts_with(p) {
                // `a?.5:b` is a conditional, not an optional chain.
                if *p == b"?." && rest.get(2).is_some_and(u8::is_ascii_digit) {
                    return 1;
                }
                return 2;
            }
        }
        1
    }

    // -- emission --------------------------------------------------------

    /// Emits one token: the separator it needs, then its text, and records it
    /// as the new previous token.
    fn token(&mut self, kind: Kind, start: usize, end: usize, gap: &Gap) {
        let src = self.src;
        let text = &src[start..end];
        if let Some(t) = self.trace.as_mut() {
            t.push((start, end));
        }

        self.flush_comments(gap);
        self.nl_before = gap.newline;

        if kind == Kind::Punct && text == "}" {
            self.drop_removable_semi();
            self.last_semi = None;
        }

        self.emit_separator(kind, text, gap);

        let stmt_start = self.at_stmt_start();
        let prev_text = self.prev.map(|p| &src[p.start..p.end]);
        let dot_before = matches!(prev_text, Some("." | "?."))
            && self.prev.is_some_and(|p| p.kind == Kind::Punct);

        let mut info = Prev {
            kind,
            start,
            end,
            nl: Nl::Maybe,
            regex_ok: false,
            paren: None,
            closed: None,
            stmt_start,
            dot_before,
            label: false,
        };

        match kind {
            Kind::Word => self.classify_word(&mut info, text, stmt_start),
            Kind::Num | Kind::Str | Kind::Template | Kind::Regex => {}
            Kind::Punct => {
                info.nl = Nl::Never;
                info.regex_ok = true;
                if text == ";" {
                    self.emit_semicolon(info);
                    return;
                }
                self.classify_punct(&mut info, text);
            }
        }

        self.out.push_str(text);
        self.prev = Some(info);
    }

    /// Removes the last `;` from the output when it was flagged removable and
    /// nothing has been written after it.
    fn drop_removable_semi(&mut self) {
        if let Some((len, true)) = self.last_semi
            && self.out.len() == len
        {
            self.out.pop();
        }
    }

    /// Writes the line break or space needed between the previous token and
    /// the one about to be emitted.
    fn emit_separator(&mut self, kind: Kind, text: &str, gap: &Gap) {
        if let Some(p) = self.prev
            && !self.out.ends_with('\n')
        {
            if gap.newline && self.needs_newline(&p, kind, text) {
                self.out.push('\n');
            } else if self.needs_space(&p, text) {
                self.out.push(' ');
            }
        }
    }

    /// Sets the newline and regex rules of a word token, and remembers a
    /// pending `function` or `class` so the next `(` or `{` can be classified.
    fn classify_word(&mut self, info: &mut Prev, text: &str, stmt_start: bool) {
        let kw = !info.dot_before;
        info.nl = if kw && RESTRICTED.contains(&text) {
            Nl::Always
        } else if kw && NEVER_END.contains(&text) {
            Nl::Never
        } else {
            Nl::Maybe
        };
        info.regex_ok = kw && REGEX_KEYWORDS.contains(&text);
        if kw && (text == "function" || text == "class") {
            let decl = self.is_declaration(stmt_start);
            if text == "function" {
                self.pending_fn = Some(decl);
            } else {
                self.pending_class = Some(decl);
            }
        }
    }

    /// Tells whether a `function` or `class` keyword starts a declaration
    /// (as opposed to an expression), from the token before it.
    fn is_declaration(&self, stmt_start: bool) -> bool {
        let src = self.src;
        match self.prev {
            Some(p) if p.kind == Kind::Word && !p.dot_before && &src[p.start..p.end] == "async" => {
                p.stmt_start
            }
            Some(p)
                if p.kind == Kind::Word
                    && !p.dot_before
                    && matches!(&src[p.start..p.end], "export" | "default") =>
            {
                true
            }
            _ => stmt_start,
        }
    }

    /// Updates the bracket stacks and the newline rules for a punctuator
    /// other than `;`.
    fn classify_punct(&mut self, info: &mut Prev, text: &str) {
        match text {
            "(" => self.open_paren(),
            ")" => self.close_paren(info),
            "{" => {
                let brace = self.classify_brace();
                self.braces.push(brace);
                self.asi_ctx.push(brace.asi);
                self.ternary.push(0);
            }
            "}" => self.close_brace(info),
            "[" => {
                self.asi_ctx.push(false);
                self.ternary.push(0);
            }
            "?" => {
                if let Some(t) = self.ternary.last_mut() {
                    *t += 1;
                }
            }
            ":" => self.colon(info),
            "]" | "++" | "--" => {
                if text == "]" {
                    self.asi_ctx.pop();
                    self.pop_ternary();
                }
                info.nl = Nl::Maybe;
                info.regex_ok = false;
            }
            _ => {}
        }
    }

    /// Closes a `?` of a conditional, or marks the `:` as a label colon.
    fn colon(&mut self, info: &mut Prev) {
        match self.ternary.last_mut() {
            Some(t) if *t > 0 => *t -= 1,
            _ => info.label = self.braces.last().is_none_or(|b| b.stmt_ctx),
        }
    }

    /// Drops the ternary counter of the bracket level being closed.
    fn pop_ternary(&mut self) {
        if self.ternary.len() > 1 {
            self.ternary.pop();
        }
    }

    /// Records what the `(` being emitted belongs to.
    fn open_paren(&mut self) {
        let src = self.src;
        let kind = if let Some(d) = self.pending_fn.take() {
            Paren::Fn(d)
        } else if self.prev.is_some_and(|p| {
            p.kind == Kind::Word
                && !p.dot_before
                && CONTROL_KEYWORDS.contains(&&src[p.start..p.end])
        }) {
            Paren::Control
        } else {
            Paren::Other
        };
        self.parens.push(kind);
        self.asi_ctx.push(false);
        self.ternary.push(0);
    }

    /// Pops the matching `(` and sets the rules of the `)` being emitted.
    fn close_paren(&mut self, info: &mut Prev) {
        self.asi_ctx.pop();
        self.pop_ternary();
        let k = self.parens.pop().unwrap_or(Paren::Other);
        info.paren = Some(k);
        if k == Paren::Control {
            info.nl = Nl::Never;
            info.regex_ok = true;
        } else {
            info.nl = Nl::Maybe;
            info.regex_ok = false;
        }
    }

    /// Pops the matching `{` and sets the rules of the `}` being emitted.
    fn close_brace(&mut self, info: &mut Prev) {
        self.asi_ctx.pop();
        self.pop_ternary();
        let b = self.braces.pop().unwrap_or(Brace {
            ends_stmt: false,
            stmt_ctx: false,
            asi: true,
            arrow: false,
        });
        info.closed = Some(b);
        info.nl = if b.ends_stmt { Nl::Never } else { Nl::Maybe };
        info.regex_ok = b.ends_stmt || b.arrow;
    }

    /// Writes a `;` and records whether it could later be dropped.
    fn emit_semicolon(&mut self, info: Prev) {
        let src = self.src;
        let removable = match self.prev {
            None => false,
            Some(p) => {
                let pt = &src[p.start..p.end];
                let punct = p.kind == Kind::Punct;
                let after_control_paren = punct && pt == ")" && p.paren == Some(Paren::Control);
                let after_else_do =
                    p.kind == Kind::Word && !p.dot_before && matches!(pt, "else" | "do");
                let after_open = punct && matches!(pt, ";" | ":" | "(");
                !(after_open || after_control_paren || after_else_do)
            }
        };
        self.out.push(';');
        self.last_semi = Some((self.out.len(), removable));
        self.prev = Some(info);
    }

    fn at_stmt_start(&self) -> bool {
        match self.prev {
            None => true,
            Some(p) if p.kind == Kind::Punct => match &self.src[p.start..p.end] {
                ";" => true,
                "{" => self.braces.last().is_some_and(|b| b.stmt_ctx),
                "}" => p.closed.is_some_and(|b| b.ends_stmt),
                _ => false,
            },
            _ => false,
        }
    }

    /// Classifies the `{` that is being emitted (`self.prev` is the token before it).
    fn classify_brace(&mut self) -> Brace {
        const STMT: Brace = Brace {
            ends_stmt: true,
            stmt_ctx: true,
            asi: true,
            arrow: false,
        };
        // Unknown `{`: not a statement end, but still assume ASI can happen
        // inside. Erring this way only ever keeps a line break.
        const OBJ: Brace = Brace {
            ends_stmt: false,
            stmt_ctx: false,
            asi: true,
            arrow: false,
        };
        // A `{` that can only be an object literal: no ASI inside.
        const LITERAL: Brace = Brace {
            ends_stmt: false,
            stmt_ctx: false,
            asi: false,
            arrow: false,
        };
        let src = self.src;
        let after_word_or_paren = self
            .prev
            .is_some_and(|p| p.kind == Kind::Word || p.paren.is_some());
        if after_word_or_paren && let Some(decl) = self.pending_class.take() {
            return Brace {
                ends_stmt: decl,
                stmt_ctx: false,
                asi: true,
                arrow: false,
            };
        }
        let Some(p) = self.prev else { return STMT };
        let pt = &src[p.start..p.end];
        match p.kind {
            Kind::Punct => match pt {
                ")" => match p.paren {
                    Some(Paren::Fn(false)) => Brace {
                        ends_stmt: false,
                        stmt_ctx: true,
                        asi: true,
                        arrow: false,
                    },
                    _ => STMT,
                },
                "=>" => Brace {
                    ends_stmt: false,
                    stmt_ctx: true,
                    asi: true,
                    arrow: true,
                },
                ";" => STMT,
                "{" => {
                    if self.braces.last().is_some_and(|b| b.stmt_ctx) {
                        STMT
                    } else {
                        OBJ
                    }
                }
                "}" => {
                    if p.closed.is_some_and(|b| b.ends_stmt) || self.nl_before {
                        STMT
                    } else {
                        OBJ
                    }
                }
                // A `{` right after an operator is an expression: an object literal.
                ":" if p.label => STMT,
                "]" | "++" | "--" if self.nl_before => STMT,
                ":" | "]" | "++" | "--" => OBJ,
                _ => LITERAL,
            },
            Kind::Num | Kind::Str | Kind::Template | Kind::Regex if self.nl_before => STMT,
            Kind::Word if self.nl_before && !p.dot_before && !is_keyword_like(pt) => STMT,
            Kind::Word if !p.dot_before && matches!(pt, "else" | "do" | "try" | "finally") => STMT,
            _ => OBJ,
        }
    }

    fn needs_newline(&self, p: &Prev, next_kind: Kind, next_text: &str) -> bool {
        match p.nl {
            Nl::Never => false,
            Nl::Always => true,
            Nl::Maybe => {
                // Inside `(...)`, `[...]` or an object literal nothing is a
                // statement boundary, so a line break never matters.
                if !self.asi_ctx.last().copied().unwrap_or(true) {
                    return false;
                }
                match next_kind {
                    Kind::Word => !matches!(next_text, "in" | "instanceof"),
                    Kind::Num | Kind::Str | Kind::Regex | Kind::Template => true,
                    // Tokens that can start a statement. `( [ + - / /=` also
                    // continue an expression, but where the previous statement
                    // cannot continue (`let a`, an arrow function body...) ASI
                    // turns the break into a `;`, so the break has to stay.
                    Kind::Punct => matches!(
                        next_text,
                        "{" | "!"
                            | "~"
                            | "++"
                            | "--"
                            | "#"
                            | "@"
                            | "("
                            | "["
                            | "+"
                            | "-"
                            | "/"
                            | "/="
                    ),
                }
            }
        }
    }

    fn needs_space(&self, p: &Prev, next_text: &str) -> bool {
        let Some(&last) = self.out.as_bytes().last() else {
            return false;
        };
        let first = next_text.as_bytes()[0];
        (is_word_byte(last) && is_word_byte(first))
            || (p.kind == Kind::Regex && is_word_byte(first))
            || (p.kind == Kind::Num
                && first == b'.'
                && self.src[p.start..p.end]
                    .bytes()
                    .all(|c| c.is_ascii_digit() || c == b'_'))
            || (last == b'+' && first == b'+')
            || (last == b'-' && first == b'-')
            || (last == b'/' && (first == b'/' || first == b'*'))
            || (last == b'<' && first == b'!')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> String {
        minify(s).unwrap()
    }

    #[test]
    fn strips_comments_and_spaces() {
        assert_eq!(m("var a = 1; // c\n/* x */ var b = 2;"), "var a=1;var b=2;");
        assert_eq!(
            m("function f ( a , b ) { return a + b ; }"),
            "function f(a,b){return a+b}"
        );
    }

    #[test]
    fn keeps_asi_breaks() {
        assert_eq!(m("var a = 1\nvar b = 2"), "var a=1\nvar b=2");
        assert_eq!(m("a++\nb++"), "a++\nb++");
        assert_eq!(m("a = b\n++c"), "a=b\n++c");
        assert_eq!(m("return\n1"), "return\n1");
        assert_eq!(m("x = function(){}\nfoo()"), "x=function(){}\nfoo()");
        assert_eq!(m("x = {}\nfoo()"), "x={}\nfoo()");
        assert_eq!(m("if (a) b()\nelse c()"), "if(a)b()\nelse c()");
        assert_eq!(m("foo()\n{ bar() }"), "foo()\n{bar()}");
    }

    #[test]
    fn drops_useless_breaks() {
        assert_eq!(m("a =\n b +\n c"), "a=b+c");
        assert_eq!(m("if (a)\n  b()\nelse\n  c()"), "if(a)b()\nelse c()");
        assert_eq!(
            m("function f(){\n}\nfunction g(){\n}"),
            "function f(){}function g(){}"
        );
        assert_eq!(m("foo\n.bar\n.baz()"), "foo.bar.baz()");
        assert_eq!(m("x = [\n1,\n2\n]"), "x=[1,2]");
    }

    #[test]
    fn regex_vs_division() {
        assert_eq!(m("a = b / c / d"), "a=b/c/d");
        assert_eq!(m("a = /re/g.test(b)"), "a=/re/g.test(b)");
        assert_eq!(m("x = (a + b) / 2 / 3"), "x=(a+b)/2/3");
        assert_eq!(m("if (x) /re/.test(y)"), "if(x)/re/.test(y)");
        assert_eq!(m("return /[/]/.test(a)"), "return/[/]/.test(a)");
        assert_eq!(m("x = a[0] / 2"), "x=a[0]/2");
        assert_eq!(m("typeof /a/"), "typeof/a/");
        assert_eq!(m("a = b ? /x/ : /y/"), "a=b?/x/:/y/");
        assert_eq!(m("i++ / 2"), "i++/2");
        assert_eq!(m("a /= 2"), "a/=2");
        assert_eq!(m("x = /=/.test(a)"), "x=/=/.test(a)");
        assert_eq!(m("obj.return / 2"), "obj.return/2");
        assert_eq!(
            m("function f(){}\n/re/.test(a)"),
            "function f(){}/re/.test(a)"
        );
        assert_eq!(m("x = {} / 2"), "x={}/2");
    }

    #[test]
    fn tricky_separators() {
        assert_eq!(m("a + +b"), "a+ +b");
        assert_eq!(m("a - -b"), "a- -b");
        assert_eq!(m("a + ++b"), "a+ ++b");
        assert_eq!(m("a++ + b"), "a++ +b");
        assert_eq!(m("a / /re/.exec(b)"), "a/ /re/.exec(b)");
        assert_eq!(m("1 .toString()"), "1 .toString()");
        assert_eq!(m("1..toString()"), "1..toString()");
        assert_eq!(m("x = a in b"), "x=a in b");
        assert_eq!(m("/a/g in x"), "/a/g in x");
        assert_eq!(m("return typeof x"), "return typeof x");
        assert_eq!(m("a ? .5 : b"), "a?.5:b");
        assert_eq!(m("a?.b"), "a?.b");
    }

    #[test]
    fn strings_and_templates_verbatim() {
        assert_eq!(
            m("a = 'x  //  y' + \"/* z */\""),
            "a='x  //  y'+\"/* z */\""
        );
        assert_eq!(
            m("a = `x ${ b + `y ${ c }` } z`"),
            "a=`x ${ b + `y ${ c }` } z`"
        );
        assert_eq!(m("a = `line1\n  line2`"), "a=`line1\n  line2`");
        assert_eq!(m("tag`a ${b}`"), "tag`a ${b}`");
        assert_eq!(m("a = 'it\\'s'"), "a='it\\'s'");
        assert_eq!(m("a = 'line\\\ncont'"), "a='line\\\ncont'");
    }

    #[test]
    fn semicolons_before_closing_brace() {
        assert_eq!(m("function f(){ a(); }"), "function f(){a()}");
        assert_eq!(m("if (a) { b(); } else { c(); }"), "if(a){b()}else{c()}");
        assert_eq!(m("{ while (x) ; }"), "{while(x);}");
        assert_eq!(m("for (;;) {}"), "for(;;){}");
        assert_eq!(m("if (a) { if (b); }"), "if(a){if(b);}");
        assert_eq!(m("x: { y; }"), "x:{y}");
    }

    #[test]
    fn license_comments() {
        assert_eq!(m("/*! MIT */\nvar a = 1;"), "/*! MIT */\nvar a=1;");
        assert_eq!(m("var a = 1; /*! inline */ var b = 2;"), "var a=1;var b=2;");
        let o = Options {
            keep_important_comments: false,
            ..Options::default()
        };
        assert_eq!(
            minify_with("/*! MIT */\nvar a = 1;", &o).unwrap(),
            "var a=1;"
        );
        let o = Options {
            drop_final_semicolon: true,
            ..Options::default()
        };
        assert_eq!(minify_with("var a = 1;", &o).unwrap(), "var a=1");
        assert_eq!(minify_with("if (a);", &o).unwrap(), "if(a);");
    }

    #[test]
    fn hashbang_and_unicode() {
        assert_eq!(
            m("#!/usr/bin/env node\nfoo( )"),
            "#!/usr/bin/env node\nfoo()"
        );
        assert_eq!(m("var é = 'ü'\u{a0}+\u{a0}ñ"), "var é='ü'+ñ");
        assert_eq!(m("class A { #p = 1\n  #q = 2 }"), "class A{#p=1\n#q=2}");
    }

    #[test]
    fn classes_and_arrows() {
        assert_eq!(
            m("class A extends B {\n  foo() {}\n  bar() {}\n}"),
            "class A extends B{foo(){}bar(){}}"
        );
        assert_eq!(m("const f = () => {\n}\nf()"), "const f=()=>{}\nf()");
        assert_eq!(
            m("async function f(){ await g() }"),
            "async function f(){await g()}"
        );
        assert_eq!(
            m("export default function () {}\nfoo()"),
            "export default function(){}foo()"
        );
    }

    #[test]
    fn regression_regex_inside_template_expression() {
        // quotes and backticks inside a regex must not start a string/template
        assert_eq!(
            m("x = `a-${p.replace(/[\\/:*?\"<>|]/g, '+')}.json`"),
            "x=`a-${p.replace(/[\\/:*?\"<>|]/g, '+')}.json`"
        );
        assert_eq!(
            m("x = `'${a.replace(/'/g, `'\\\\''`)}'`"),
            "x=`'${a.replace(/'/g, `'\\\\''`)}'`"
        );
        assert_eq!(
            m("x = `${ a / 2 } ${ b / 3 }`"),
            "x=`${ a / 2 } ${ b / 3 }`"
        );
    }

    #[test]
    fn regression_asi_before_tokens_that_also_continue_expressions() {
        // `let a` cannot continue with `[`: ASI makes it two statements
        assert_eq!(m("let a\n[b, c] = d"), "let a\n[b,c]=d");
        // an arrow function body cannot be indexed
        assert_eq!(
            m("const f = () => {}\n[1, 2].forEach(f)"),
            "const f=()=>{}\n[1,2].forEach(f)"
        );
        assert_eq!(m("var a\n(b)"), "var a\n(b)");
        assert_eq!(m("var a\n`x`"), "var a\n`x`");
        assert_eq!(m("var a\n+b"), "var a\n+b");
        // but inside parentheses, brackets and object literals it is free
        assert_eq!(m("f(a\n+ b)"), "f(a+b)");
        assert_eq!(m("x = [a\n+ b]"), "x=[a+b]");
        assert_eq!(m("x = { a: b\n+ c }"), "x={a:b+c}");
    }

    #[test]
    fn regression_catch_without_binding() {
        assert_eq!(
            m("try { a } catch {\n x = []\n y = 0 }"),
            "try{a}catch{x=[]\ny=0}"
        );
    }

    #[test]
    fn regression_line_separator_in_template_expression_does_not_hang() {
        assert!(minify("`${\u{2028}").is_err());
        assert_eq!(m("`${\u{2028}a}`"), "`${\u{2028}a}`");
    }

    #[test]
    fn html_like_comments() {
        assert_eq!(
            m("var a=1;\n<!-- hi\nconsole.log(a)"),
            "var a=1;console.log(a)"
        );
        assert_eq!(m("x=a<!--b\nconsole.log(x)"), "x=a\nconsole.log(x)");
        assert_eq!(
            m("var a=1;\n-->c\nconsole.log(a)"),
            "var a=1;console.log(a)"
        );
        assert_eq!(m("/*\n*/-->c\nx"), "x");
        assert_eq!(m("a = '<!--'; b = `-->`"), "a='<!--';b=`-->`");
        assert_eq!(m("x = a --> 0"), "x=a-->0");
    }

    #[test]
    fn regex_after_statement_block_brace() {
        for src in [
            "switch(1){case 1:{}\n/ +/.test(s)}",
            "lbl:{}\n/ a  b/.test(s)",
            "x=1\n{}\n/ a  b/.test(s)",
            "var f=()=>{}\n/ x  y/.test(s)",
        ] {
            assert!(m(src).contains("/ "), "{src}");
        }
        assert_eq!(m("a = {}\n/ 2 / 1"), "a={}\n/2/1");
        assert_eq!(m("a = x ? {} : 1\n/ 2 / 1"), "a=x?{}:1\n/2/1");
        assert_eq!(m("a = function(){}\n/ 2 / 1"), "a=function(){}\n/2/1");
    }

    #[test]
    fn regex_after_of() {
        assert_eq!(
            m("for(const x of /a  b/.exec(s));"),
            "for(const x of/a  b/.exec(s));"
        );
    }

    #[test]
    fn template_nesting_is_limited() {
        let deep = "`${".repeat(60_000);
        let e = minify(&deep).unwrap_err();
        assert!(e.to_string().contains("too deep"));
        assert_eq!((e.line, e.column > 0), (1, true));
        let ok = format!("{}1{}", "`${".repeat(50), "}`".repeat(50));
        assert!(minify(&ok).is_ok());
    }

    #[test]
    fn errors() {
        assert!(minify("var a = 'abc").is_err());
        assert!(minify("/* open").is_err());
        assert!(minify("a = `abc").is_err());
        assert!(minify("a = /abc").is_err());
        let e = minify("var a = 1;\nvar b = 'x").unwrap_err();
        assert_eq!((e.line, e.column), (2, 9));
    }

    #[test]
    fn garbage_does_not_panic() {
        for s in [
            "", "{", "}", ")", "((", "/", "a/", "`${", "'\\", "\\", "#", "1e", "0x", ".", "a?.",
            "@", "é", "\u{2028}",
        ] {
            let _ = minify(s);
        }
    }
}
