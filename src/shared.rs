//! Pure text functions shared by the macro (static text, at compile time) and the
//! runtime (values, at render time).
//!
//! This file exists twice, as `macros/src/escape.rs` and `src/shared.rs`: a
//! proc-macro crate cannot export functions, and a published crate cannot read
//! files outside its own folder. A test in `ramen` fails if the copies differ.
#![allow(dead_code)]

/// Bytes that `escape` replaces, as a table: one lookup per byte on the hot path.
const SPECIAL: [bool; 256] = {
    let mut t = [false; 256];
    t[b'&' as usize] = true;
    t[b'<' as usize] = true;
    t[b'>' as usize] = true;
    t[b'"' as usize] = true;
    t[b'\'' as usize] = true;
    t
};

pub fn escape(s: &str, buf: &mut String) {
    // Copy clean runs in one go. The five escaped characters are ASCII, so
    // slicing at their byte index never splits a multi-byte character.
    let mut last = 0;
    for (i, &b) in s.as_bytes().iter().enumerate() {
        if !SPECIAL[b as usize] {
            continue;
        }
        let entity = match b {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            _ => "&#39;",
        };
        buf.push_str(&s[last..i]);
        buf.push_str(entity);
        last = i + 1;
    }
    buf.push_str(&s[last..]);
}

/// The inverse of [`escape`], plus the entities people type by hand in HTML files.
/// Text without `&` is returned as it is, without a copy.
pub fn decode_entities(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains('&') {
        return s.into();
    }
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .into()
}

/// Characters that always get a backslash in Markdown text.
const MD_ALWAYS: &str = "\\`*_[]<>|#~";
/// Characters that only matter at the start of a line (list and heading markers).
const MD_LINE_START: &str = "-+=";

/// Writes `s` as literal Markdown text: nothing in it can start a link, a heading,
/// a list, emphasis or a table cell. Control characters are dropped.
pub fn md_escape(s: &str, line_start: bool, out: &mut String) {
    // `fresh`: only indentation seen on this line. `digits`: and then only digits,
    // so a following `.` or `)` would make an ordered list item.
    let (mut fresh, mut digits) = (line_start, false);
    for c in s.chars() {
        if c.is_control() && c != '\n' && c != '\t' {
            continue;
        }
        let needs_escape = MD_ALWAYS.contains(c)
            || (MD_LINE_START.contains(c) && fresh && !digits)
            || (matches!(c, '.' | ')') && digits);
        if needs_escape {
            out.push('\\');
        }
        out.push(c);
        match c {
            '\n' => (fresh, digits) = (true, false),
            ' ' | '\t' if fresh && !digits => {}
            '0'..='9' if fresh => digits = true,
            _ => (fresh, digits) = (false, false),
        }
    }
}

/// The exact inverse of [`md_escape`], for text that ends up inside a code span
/// or block, where backslashes are not escapes.
pub fn md_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = chars.peek().is_some_and(|n| {
            MD_ALWAYS.contains(*n) || MD_LINE_START.contains(*n) || matches!(n, '.' | ')')
        });
        if c == '\\' && escaped {
            out.push(chars.next().unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

/// A URL inside `[text](url)`: nothing in it can close the parenthesis early.
pub fn md_url(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '`' => out.push_str("%60"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
}
