//! Runtime half of the Markdown output. `html!` emits calls to these functions;
//! they are public for the macro, not for application code.
//!
//! Every template is compiled to one render path that can produce either HTML or
//! Markdown: static text comes as an (html, markdown) pair, and elements whose
//! Markdown shape depends on their content (list items, links, code, tables) are
//! rendered first, then rewritten in place.

use crate::{AttrValue, Ctx, shared};

/// In static Markdown text: a block boundary (blank line).
const BREAK: char = '\u{1}';
/// In static Markdown text: a hard line break (`<br>`).
const LINE: char = '\u{2}';
/// Separates the pieces of a link or image while it is being rendered:
/// `\0h<url>\0t<text>` for links, `\0s<src>\0a<alt>` for images.
const PART: char = '\0';

/// A piece of static output.
pub fn lit(buf: &mut String, ctx: &Ctx, html: &str, md: &str) {
    if ctx.markdown {
        push(buf, md)
    } else {
        buf.push_str(html)
    }
}

/// Static output inside `<pre>`: whitespace is content.
pub fn lit_verbatim(buf: &mut String, ctx: &Ctx, html: &str, md: &str) {
    buf.push_str(if ctx.markdown { md } else { html })
}

// ponytail: char by char, fine for the Markdown path. Pre-split the literal at
// compile time if this ever shows up in a profile.
fn push(buf: &mut String, md: &str) {
    for c in md.chars() {
        match c {
            BREAK => block(buf),
            LINE => buf.push_str("\\\n"),
            // HTML whitespace rules: runs collapse, none at the start of a line.
            c if c.is_whitespace() => {
                if !(buf.is_empty() || buf.ends_with([' ', '\n'])) {
                    buf.push(' ');
                }
            }
            c => buf.push(c),
        }
    }
}

/// Ends the current block: the next output starts after a blank line.
fn block(buf: &mut String) {
    buf.truncate(buf.trim_end().len());
    if !buf.is_empty() {
        buf.push_str("\n\n");
    }
}

fn line(buf: &mut String) {
    if !buf.is_empty() && !buf.ends_with('\n') {
        buf.push('\n');
    }
}

/// A value in element content.
pub fn text(s: &str, buf: &mut String, ctx: &Ctx) {
    if ctx.markdown {
        let line_start = buf.is_empty() || buf.ends_with('\n');
        shared::md_escape(s, line_start, buf)
    } else {
        shared::escape(s, buf)
    }
}

/// A dynamic attribute. In Markdown only link and image attributes are kept
/// (`part` says which piece this is, `\0` for none).
pub fn attr<V: AttrValue>(
    value: V,
    name: &str,
    is_url: bool,
    part: char,
    buf: &mut String,
    ctx: &Ctx,
) {
    if !ctx.markdown {
        return value.write_attr(name, is_url, buf);
    }
    if part == PART {
        return;
    }
    // Reuse the HTML path so the value goes through the same URL allowlist.
    let mut html = String::new();
    value.write_attr(name, is_url, &mut html);
    if html.is_empty() {
        return; // `false` or `None`: the attribute is absent.
    }
    // A boolean attribute (` required`) has no value.
    let quoted = html.split_once("=\"").map_or("", |(_, quoted)| quoted);
    let value = shared::decode_entities(quoted.trim_end_matches('"'));
    buf.push(PART);
    buf.push(part);
    if matches!(part, 'h' | 's' | 'u') {
        shared::md_url(&value, buf)
    } else {
        shared::md_escape(&value, false, buf)
    }
}

/// Takes back what was rendered since `start`.
fn take(buf: &mut String, start: usize) -> String {
    // A block boundary may have trimmed spaces that were before `start`.
    buf.split_off(start.min(buf.len()))
}

fn pieces(parts: &str, key: char) -> impl Iterator<Item = &str> {
    parts
        .split(PART)
        .skip(1)
        .filter_map(move |p| p.strip_prefix(key))
        .map(str::trim)
}

fn piece(parts: &str, key: char) -> &str {
    pieces(parts, key).next().unwrap_or_default()
}

/// `<a href>`: `\0h<url>\0t<text>` becomes `[text](url)`.
pub fn link(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    let text = piece(&parts, 't').replace('\n', " ");
    let (url, text) = (piece(&parts, 'h'), text.trim());
    match (url.is_empty(), text.is_empty()) {
        (true, _) => buf.push_str(text),
        (false, true) => buf.push_str(&format!("<{url}>")),
        (false, false) => buf.push_str(&format!("[{text}]({url})")),
    }
}

/// `<img>`: `\0s<src>\0a<alt>` becomes `![alt](src)`.
pub fn image(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    let (src, alt) = (piece(&parts, 's'), piece(&parts, 'a'));
    if src.is_empty() {
        buf.push_str(alt)
    } else {
        buf.push_str(&format!("![{alt}]({src})"))
    }
}

/// `<li>`: prefixes the content with a bullet and indents its other lines, so
/// nested lists and paragraphs stay inside the item.
pub fn item(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = take(buf, start);
    let body = body.trim();
    if body.is_empty() {
        return;
    }
    line(buf);
    buf.push_str("- ");
    for (i, l) in body.lines().enumerate() {
        if i > 0 {
            buf.push('\n');
            if !l.is_empty() {
                buf.push_str("  ");
            }
        }
        buf.push_str(l);
    }
    buf.push('\n');
}

/// `<ol>`: numbers the bullets its items produced.
pub fn ordered(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = take(buf, start);
    let mut n = 0;
    for l in body.split_inclusive('\n') {
        if let Some(rest) = l.strip_prefix("- ") {
            n += 1;
            buf.push_str(&format!("{n}. {rest}"));
        } else if l.starts_with("  ") {
            // "1. " is one wider than "- ".
            buf.push(' ');
            buf.push_str(l);
        } else {
            buf.push_str(l);
        }
    }
}

/// `<blockquote>`.
pub fn quote(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = take(buf, start);
    line(buf);
    for l in body.trim().lines() {
        buf.push_str(if l.is_empty() { ">" } else { "> " });
        buf.push_str(l);
        buf.push('\n');
    }
}

fn backticks(s: &str) -> usize {
    s.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

/// `<pre>`: a fenced block, with a fence longer than any backtick run inside.
pub fn fence(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = shared::md_unescape(&take(buf, start));
    let fence = "`".repeat(backticks(&body).max(2) + 1);
    line(buf);
    buf.push_str(&format!("{fence}\n{}\n{fence}\n", body.trim_matches('\n')));
}

/// `<code>` outside `<pre>`.
pub fn code(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = shared::md_unescape(&take(buf, start));
    let body = body.trim();
    let ticks = "`".repeat(backticks(body) + 1);
    let pad = if body.starts_with('`') || body.ends_with('`') {
        " "
    } else {
        ""
    };
    buf.push_str(&format!("{ticks}{pad}{body}{pad}{ticks}"));
}

/// `<td>` / `<th>`.
pub fn cell(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = take(buf, start);
    buf.push_str(&format!("| {} ", body.trim().replace('\n', " ")));
}

/// `<tr>`.
pub fn row(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = take(buf, start);
    if body.trim().is_empty() {
        return;
    }
    line(buf);
    buf.push_str(body.trim());
    buf.push_str(" |\n");
}

/// `<table>`: Markdown needs a separator line under the first row.
pub fn table(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let body = take(buf, start);
    let mut rows = body.trim().lines();
    let Some(head) = rows.next() else { return };
    // Cell separators are the `|` that are not escaped.
    let cells = (head.matches('|').count() - head.matches("\\|").count()).saturating_sub(1);
    line(buf);
    buf.push_str(&format!("{head}\n|{}\n", " --- |".repeat(cells.max(1))));
    for r in rows {
        buf.push_str(r);
        buf.push('\n');
    }
}

// Forms. A form reads as an action: what it does, where it posts, the fields it
// expects. That is enough for an agent to send the request itself instead of
// clicking through the page. Pieces: n name, y type, r required, v value,
// o option, u action URL, m method, c confirmation sentence.

fn field(buf: &mut String, parts: &str, kind: &str) {
    let name = piece(parts, 'n');
    if name.is_empty() {
        return; // A control without a name is not submitted.
    }
    let mut notes = vec![kind.to_string()];
    if pieces(parts, 'r').next().is_some() {
        notes.push("required".into());
    }
    let value = piece(parts, 'v');
    if !value.is_empty() && kind != "password" {
        notes.push(format!("value \"{value}\""));
    }
    line(buf);
    buf.push_str(&format!("- {name} ({})\n", notes.join(", ")));
}

/// `<input>`.
pub fn input(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    let kind = match piece(&parts, 'y') {
        "" => "text",
        "submit" | "button" | "reset" | "image" => return,
        kind => kind,
    };
    field(buf, &parts, kind);
}

/// `<textarea>`.
pub fn textarea(buf: &mut String, ctx: &Ctx, start: usize) {
    if ctx.markdown {
        let parts = take(buf, start);
        field(buf, &parts, "text, multiple lines");
    }
}

/// `<option>`: its value, or its text when it has no `value`.
pub fn option(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    let key = if pieces(&parts, 'o').next().is_some() {
        'o'
    } else {
        't'
    };
    buf.push_str(&format!("{PART}o{}", piece(&parts, key)));
}

/// `<select>`.
pub fn select(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    let options: Vec<&str> = pieces(&parts, 'o').collect();
    field(buf, &parts, &format!("one of: {}", options.join(", ")));
}

/// `<button>`: a submit button names the action of its form. It is left as a
/// `\0b<text>\0;` span that the form picks up; outside a form it is dropped.
pub fn button(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    if !matches!(piece(&parts, 'y'), "button" | "reset") {
        let text = piece(&parts, 't').replace('\n', " ");
        buf.push_str(&format!("{PART}b{}{PART};", text.trim()));
    }
}

/// Removes the button spans from `s` and returns their texts.
fn buttons(s: &mut String) -> Vec<String> {
    let mut found = Vec::new();
    while let Some(open) = s.find("\0b") {
        let close = s[open..].find("\0;").map_or(s.len(), |i| open + i + 2);
        found.push(s[open + 2..close].trim_end_matches("\0;").to_string());
        s.replace_range(open..close, "");
    }
    found
}

/// `<form>`.
pub fn form(buf: &mut String, ctx: &Ctx, start: usize) {
    if !ctx.markdown {
        return;
    }
    let parts = take(buf, start);
    let (head, body) = parts.split_once("\0t").unwrap_or((&parts, ""));
    let mut body = body.to_string();
    let title = buttons(&mut body).into_iter().find(|t| !t.is_empty());
    let method = match piece(head, 'm') {
        // Closes a <dialog> in the browser: nothing is sent to the server.
        m if m.eq_ignore_ascii_case("dialog") => return,
        "" => "GET".to_string(),
        method => method.to_uppercase(),
    };
    let url = match piece(head, 'u') {
        "" => "(current URL)",
        url => url,
    };
    line(buf);
    buf.push_str(&format!(
        "Action: **{}** `{method} {url}`\n",
        title.as_deref().unwrap_or("Submit")
    ));
    let confirm = piece(head, 'c');
    if !confirm.is_empty() {
        buf.push_str(&format!("\nAsk a person before submitting: {confirm}\n"));
    }
    buf.push('\n');
    buf.push_str(body.trim());
    buf.push('\n');
}

/// Elements with nothing to read (`<script>`, `<button>`, ...): drops what they rendered.
pub fn skip(buf: &mut String, ctx: &Ctx, start: usize) {
    if ctx.markdown {
        buf.truncate(start.min(buf.len()));
    }
}

/// End of a whole document.
pub fn finish(buf: &mut String) {
    buttons(buf); // Buttons that were not in a form do nothing an agent can use.
    let trimmed = buf.trim().to_string();
    *buf = trimmed;
    buf.push('\n');
}
