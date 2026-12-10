//! HTML templating with security built into the template compiler.
//!
//! ```
//! use ramen::{Ctx, html};
//! let name = "<b>World</b>";
//! let page = html! { <p class="greeting">"Hello, " {name}</p> };
//! assert_eq!(page.render(&Ctx::default()), r#"<p class="greeting">Hello, &lt;b&gt;World&lt;/b&gt;</p>"#);
//! ```
//!
//! Inline event handlers do not compile:
//!
//! ```compile_fail
//! ramen::html! { <button onclick="steal()">"x"</button> };
//! ```
//!
//! Nor a script body that would close its own element:
//!
//! ```compile_fail
//! ramen::html! { <script>"let s = '</script><script>alert(1)';"</script> };
//! ```
//!
//! Neither does a hand-written nonce:
//!
//! ```compile_fail
//! ramen::html! { <script nonce="abc">"x"</script> };
//! ```
//!
//! Nor dynamic values where escaping does not protect: `srcdoc` (decoded, then
//! parsed as a document), `style` (CSS), a `<meta http-equiv>` refresh, and SVG
//! animation values that can rewrite an `href`:
//!
//! ```compile_fail
//! let page = "<script>alert(1)</script>";
//! ramen::html! { <iframe srcdoc={page}></iframe> };
//! ```
//!
//! ```compile_fail
//! let css = "background:url(x)";
//! ramen::html! { <p style={css}></p> };
//! ```
//!
//! ```compile_fail
//! let to = "0;url=javascript:alert(1)";
//! ramen::html! { <meta http-equiv="refresh" content={to} /> };
//! ```
//!
//! ```compile_fail
//! let v = "refresh";
//! ramen::html! { <meta http-equiv={v} content="0" /> };
//! ```
//!
//! ```compile_fail
//! let js = "javascript:alert(1)";
//! ramen::html! { <svg><a><set attributeName="href" to={js} /></a></svg> };
//! ```
//!
//! A dynamic `content` on any other `<meta>` stays allowed:
//!
//! ```
//! let d = "A <guestbook>";
//! let out = ramen::html! { <meta name="description" content={d} /> }.render(&ramen::Ctx::default());
//! assert_eq!(out, r#"<meta name="description" content="A &lt;guestbook&gt;">"#);
//! ```

extern crate self as ramen;

#[cfg(feature = "actix")]
pub mod actix;
#[doc(hidden)]
pub mod md;
#[cfg(test)]
mod props;
mod shared;
#[cfg(kani)]
mod verify;

pub use shared::escape;

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The ready-made components. To change one, copy it into your project with
/// `ramen add <name>` and edit your copy.
#[cfg(feature = "ui")]
#[path = "../registry/mod.rs"]
pub mod ui;

pub use ramen_macros::{html, html_file};

/// Per-request values the templates need. Built by the middleware, or by hand in tests.
#[derive(Clone, Default)]
pub struct Ctx {
    /// CSP nonce, written on every `<script>` and `<style>`.
    pub nonce: String,
    /// Render Markdown instead of HTML: the same templates, for AI agents.
    pub markdown: bool,
}

/// A piece of HTML, rendered lazily so it can read the request [`Ctx`].
// ponytail: one Box per html! call that captures values (a closure capturing nothing
// is free); make it generic over the closure if profiling ever shows it.
pub struct Markup<'a> {
    render: Box<RenderFn<'a>>,
    /// Largest output this template has produced, to reserve the buffer once.
    size: Option<&'static AtomicUsize>,
}
type RenderFn<'a> = dyn FnOnce(&mut String, &Ctx) + 'a;

impl<'a> Markup<'a> {
    pub fn new(f: impl FnOnce(&mut String, &Ctx) + 'a) -> Self {
        Self {
            render: Box::new(f),
            size: None,
        }
    }

    /// What `html!` builds: `size` is shared by every render of one template.
    #[doc(hidden)]
    pub fn sized(size: &'static AtomicUsize, f: impl FnOnce(&mut String, &Ctx) + 'a) -> Self {
        Self {
            render: Box::new(f),
            size: Some(size),
        }
    }

    pub fn render(self, ctx: &Ctx) -> String {
        // ponytail: the largest page seen so far is reserved every time; a template
        // that renders one huge page and then small ones keeps the large reservation.
        let mut buf = String::with_capacity(self.size.map_or(0, |s| s.load(Relaxed)));
        (self.render)(&mut buf, ctx);
        if let Some(size) = self.size {
            size.fetch_max(buf.len(), Relaxed);
        }
        if ctx.markdown {
            md::finish(&mut buf);
        }
        buf
    }
}

impl Default for Markup<'_> {
    fn default() -> Self {
        Self::new(|_, _| {})
    }
}

/// Escape hatch: HTML you vouch for, written without escaping.
pub struct Raw<T>(pub T);

/// An image as a `data:` URL, for `src={...}`: the one kind of `data:` URL let
/// through. PNG, JPEG, GIF or WebP in base64, nothing else; never SVG, which can
/// carry scripts. A value that does not match becomes `#`, like any refused URL.
///
/// ```
/// use ramen::{Ctx, DataImage, html};
/// let png: &[u8] = b"\x89PNG\r\n\x1a\n...";
/// let avatar = DataImage::encode(png).unwrap(); // the type comes from the bytes
/// let out = html! { <img src={avatar} alt="" /> }.render(&Ctx::default());
/// assert!(out.starts_with(r#"<img src="data:image/png;base64,iVBORw0KGgo"#));
///
/// let svg = DataImage("data:image/svg+xml;base64,PHN2Zz4=");
/// let out = html! { <img src={svg} alt="" /> }.render(&Ctx::default());
/// assert_eq!(out, r##"<img src="#" alt="">"##);
/// ```
pub struct DataImage<T>(pub T);

impl DataImage<String> {
    /// Encodes image bytes, typed by their signature. `None` if they are not PNG,
    /// JPEG, GIF or WebP.
    pub fn encode(bytes: &[u8]) -> Option<Self> {
        let mime = match bytes {
            [0x89, b'P', b'N', b'G', ..] => "png",
            [0xff, 0xd8, 0xff, ..] => "jpeg",
            [b'G', b'I', b'F', b'8', ..] => "gif",
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => "webp",
            _ => return None,
        };
        const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut url = String::with_capacity(23 + bytes.len().div_ceil(3) * 4);
        url.push_str("data:image/");
        url.push_str(mime);
        url.push_str(";base64,");
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
            for i in 0..4 {
                url.push(if i <= chunk.len() {
                    B64[(n >> (18 - 6 * i) & 63) as usize] as char
                } else {
                    '='
                });
            }
        }
        Some(Self(url))
    }
}

/// `data:image/{png,jpeg,gif,webp};base64,` then base64 only: nothing a browser
/// could run, and no character to escape.
fn data_image(url: &str) -> bool {
    ["png", "jpeg", "gif", "webp"].iter().any(|mime| {
        url.strip_prefix("data:image/")
            .and_then(|rest| rest.strip_prefix(mime))
            .and_then(|rest| rest.strip_prefix(";base64,"))
            .is_some_and(|data| {
                data.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
            })
    })
}

impl<T: AsRef<str>> AttrValue for DataImage<T> {
    fn write_attr(self, name: &str, _: bool, buf: &mut String) {
        let url = self.0.as_ref();
        write_str_attr(if data_image(url) { url } else { "#" }, name, false, buf)
    }
}

/// Data for your scripts, without `Raw`: `{Json("user", json)}` renders
/// `<script type="application/json" id="user">...</script>`. Pass JSON text, from
/// `serde_json::to_string` or any serializer; read it with
/// `JSON.parse(document.getElementById("user").textContent)`.
///
/// `<`, `>` and `&` are written as `\u003c`, `\u003e`, `\u0026`: the same JSON,
/// and no `</script>` or `<!--` can end the block early. The block is data, not
/// code, so it needs no nonce. It is left out of the Markdown rendering.
///
/// ```
/// use ramen::{Ctx, Json, html};
/// let json = r#"{"name":"</script><script>alert(1)"}"#;
/// let out = html! { <body>{Json("user", json)}</body> }.render(&Ctx::default());
/// assert_eq!(
///     out,
///     r#"<body><script type="application/json" id="user">{"name":"\u003c/script\u003e\u003cscript\u003ealert(1)"}</script></body>"#
/// );
/// ```
pub struct Json<I, J>(pub I, pub J);

impl<I: AsRef<str>, J: AsRef<str>> Render for Json<I, J> {
    fn render_to(self, buf: &mut String, ctx: &Ctx) {
        if ctx.markdown {
            return;
        }
        buf.push_str(r#"<script type="application/json" id=""#);
        escape(self.0.as_ref(), buf);
        buf.push_str("\">");
        let json = self.1.as_ref();
        buf.reserve(json.len());
        for c in json.chars() {
            match c {
                '<' => buf.push_str("\\u003c"),
                '>' => buf.push_str("\\u003e"),
                '&' => buf.push_str("\\u0026"),
                c => buf.push(c),
            }
        }
        buf.push_str("</script>");
    }
}

/// Allowlist: relative URLs, or an http/https/mailto/tel scheme. Anything else
/// (`javascript:`, `data:`, `vbscript:`, whitespace tricks) is refused.
fn safe_url(s: &str) -> bool {
    match s.trim_start_matches(|c: char| c <= ' ').split_once(':') {
        Some((scheme, _)) if !scheme.contains(['/', '?', '#']) => {
            ["http", "https", "mailto", "tel"]
                .iter()
                .any(|ok| scheme.eq_ignore_ascii_case(ok))
        }
        _ => true,
    }
}

/// A value usable as `{value}` in element content.
pub trait Render {
    fn render_to(self, buf: &mut String, ctx: &Ctx);
}

/// A value usable as `attr={value}`. `bool` and `Option` toggle the attribute.
pub trait AttrValue {
    fn write_attr(self, name: &str, is_url: bool, buf: &mut String);
}

impl Render for Markup<'_> {
    fn render_to(self, buf: &mut String, ctx: &Ctx) {
        (self.render)(buf, ctx)
    }
}

impl<T: AsRef<str>> Render for Raw<T> {
    fn render_to(self, buf: &mut String, _: &Ctx) {
        buf.push_str(self.0.as_ref())
    }
}

impl<T: Render> Render for Option<T> {
    fn render_to(self, buf: &mut String, ctx: &Ctx) {
        if let Some(v) = self {
            v.render_to(buf, ctx)
        }
    }
}

impl<T: Render> Render for Vec<T> {
    fn render_to(self, buf: &mut String, ctx: &Ctx) {
        for v in self {
            v.render_to(buf, ctx)
        }
    }
}

impl AttrValue for bool {
    fn write_attr(self, name: &str, _: bool, buf: &mut String) {
        if self {
            buf.push(' ');
            buf.push_str(name);
        }
    }
}

impl<T: AttrValue> AttrValue for Option<T> {
    fn write_attr(self, name: &str, is_url: bool, buf: &mut String) {
        if let Some(v) = self {
            v.write_attr(name, is_url, buf)
        }
    }
}

fn write_str_attr(value: &str, name: &str, is_url: bool, buf: &mut String) {
    buf.push(' ');
    buf.push_str(name);
    buf.push_str("=\"");
    escape(
        if is_url && !safe_url(value) {
            "#"
        } else {
            value
        },
        buf,
    );
    buf.push('"');
}

macro_rules! impl_text {
    (str: $($s:ty),*; display: $($d:ty),*) => {
        $(impl Render for $s {
            fn render_to(self, buf: &mut String, ctx: &Ctx) { md::text(&self, buf, ctx) }
        }
        impl AttrValue for $s {
            fn write_attr(self, name: &str, is_url: bool, buf: &mut String) {
                write_str_attr(&self, name, is_url, buf)
            }
        })*
        $(impl Render for $d {
            fn render_to(self, buf: &mut String, ctx: &Ctx) {
                display(self, |s| md::text(s, buf, ctx))
            }
        }
        impl AttrValue for $d {
            fn write_attr(self, name: &str, is_url: bool, buf: &mut String) {
                display(self, |s| write_str_attr(s, name, is_url, buf))
            }
        })*
    };
}

/// Formats a number or a char on the stack, so `{n}` allocates nothing. Only a float
/// longer than the buffer (`1e300` prints 301 digits) takes the heap.
fn display(value: impl std::fmt::Display, f: impl FnOnce(&str)) {
    use std::fmt::Write;
    struct Stack {
        bytes: [u8; 64],
        len: usize,
    }
    impl Write for Stack {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            let end = self.len + s.len();
            let room = self.bytes.get_mut(self.len..end).ok_or(std::fmt::Error)?;
            room.copy_from_slice(s.as_bytes());
            self.len = end;
            Ok(())
        }
    }
    let mut stack = Stack {
        bytes: [0; 64],
        len: 0,
    };
    match write!(stack, "{value}") {
        // Whole `str` pieces were copied, so the bytes are valid UTF-8.
        Ok(()) => f(std::str::from_utf8(&stack.bytes[..stack.len]).expect("copied from str")),
        Err(_) => f(&value.to_string()),
    }
}
impl_text!(
    str: &str, String, &String, std::borrow::Cow<'_, str>;
    display: char, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64
);

impl Render for bool {
    fn render_to(self, buf: &mut String, _: &Ctx) {
        buf.push_str(if self { "true" } else { "false" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx {
            nonce: "N0NCE".into(),
            markdown: false,
        }
    }

    #[test]
    fn escape_handles_every_entity_and_multibyte_text() {
        let mut out = String::new();
        for (input, expected) in [
            ("", ""),
            ("plain", "plain"),
            ("&<>\"'", "&amp;&lt;&gt;&quot;&#39;"),
            ("é<ü>日本&🍜", "é&lt;ü&gt;日本&amp;🍜"),
            ("<a", "&lt;a"),
            ("a>", "a&gt;"),
        ] {
            out.clear();
            escape(input, &mut out);
            assert_eq!(out, expected, "{input}");
        }
    }

    #[test]
    fn escapes_text_and_attributes() {
        let evil = r#""><script>alert(1)</script>"#;
        let out = html! { <p title={evil}>{evil}</p> }.render(&ctx());
        assert!(!out.contains("<script>"), "{out}");
        assert_eq!(
            out.matches('"').count(),
            2,
            "attribute must stay closed: {out}"
        );
    }

    #[test]
    fn url_attributes_refuse_dangerous_schemes() {
        for bad in [
            "javascript:alert(1)",
            " JaVaScRiPt:alert(1)",
            "java\tscript:x",
            "data:text/html,x",
        ] {
            let out = html! { <a href={bad}>"x"</a> }.render(&ctx());
            assert_eq!(out, r##"<a href="#">x</a>"##, "{bad}");
            // SVG links still honour the old namespaced form.
            let out = html! { <svg><a xlink:href={bad}>"x"</a></svg> }.render(&ctx());
            assert!(out.contains(r##"xlink:href="#""##), "{bad} -> {out}");
        }
        for ok in [
            "/a?b=1:2",
            "https://example.com",
            "mailto:a@b.c",
            "#top",
            "a/b:c",
        ] {
            let out = html! { <a href={ok}>"x"</a> }.render(&ctx());
            assert!(out.contains(ok), "{ok} -> {out}");
        }
        // Not a URL attribute: left alone.
        assert!(
            html! { <p title={"javascript:x"}></p> }
                .render(&ctx())
                .contains("javascript:x")
        );
    }

    #[test]
    fn script_and_style_get_the_nonce() {
        let out = html! {
            <style>"p { color: red }"</style>
            <script src="/app.js"></script>
        }
        .render(&ctx());
        assert!(
            out.contains(r#"<style nonce="N0NCE">p { color: red }</style>"#),
            "{out}"
        );
        assert!(
            out.contains(r#"<script src="/app.js" nonce="N0NCE"></script>"#),
            "{out}"
        );
    }

    #[test]
    fn bool_and_option_attributes_toggle() {
        let out =
            html! { <input disabled={true} checked={false} id={Some("a")} name={None::<&str>}> }
                .render(&ctx());
        assert_eq!(out, r#"<input disabled id="a">"#);
    }

    #[derive(Default)]
    struct Button {
        variant: String,
        disabled: bool,
        children: Markup<'static>,
    }

    impl Button {
        fn render(self) -> Markup<'static> {
            html! { <button class={format!("btn btn-{}", self.variant)} disabled={self.disabled}>{self.children}</button> }
        }
    }

    #[test]
    fn components_take_props_and_children() {
        let label = "Save & quit";
        let out = html! { <Button variant="ghost" disabled><b>{label}</b></Button> }.render(&ctx());
        assert_eq!(
            out,
            r#"<button class="btn btn-ghost" disabled><b>Save &amp; quit</b></button>"#
        );
    }

    #[test]
    fn html_file_follows_the_same_rules() {
        let name = "<b>Ada</b>";
        let link = "javascript:alert(1)";
        let out = html_file!("tests/fixtures/sample.html").render(&ctx());

        // Text is taken as written: apostrophes, entities, a lone `<`.
        assert!(
            out.contains("<h1>Don't panic, &lt;b&gt;Ada&lt;/b&gt; &amp; co: 1 < 2</h1>"),
            "{out}"
        );
        assert!(!out.contains("a comment"), "{out}");
        assert!(
            out.contains(r##"<a class="link 'q'" href="#" title="a &quot;b&quot;">site</a>"##),
            "{out}"
        );
        assert!(
            out.contains(r#"<style nonce="N0NCE">"#) && out.contains("p { color: red }"),
            "{out}"
        );
        assert!(out.contains(r#"<script nonce="N0NCE">"#), "{out}");
        assert!(
            out.contains(r"if (1 < 2) { console.log('it\'s fine'); }"),
            "{out}"
        );
        assert!(
            out.starts_with("<!DOCTYPE html>")
                && out
                    .contains("<button class=\"btn btn-ghost\">\n      <b>Save</b>\n    </button>"),
            "{out}"
        );
        assert!(
            out.contains(r#"<button class="btn btn-" disabled></button>"#),
            "{out}"
        );
    }

    #[test]
    fn lists_and_raw() {
        let items = ["a", "<b>"];
        let lis: Vec<_> = items.iter().map(|i| html! { <li>{*i}</li> }).collect();
        let out = html! { <ul>{lis}</ul>{Raw("<hr>")} }.render(&ctx());
        assert_eq!(out, "<ul><li>a</li><li>&lt;b&gt;</li></ul><hr>");
    }

    fn md(markup: Markup) -> String {
        markup.render(&Ctx {
            nonce: String::new(),
            markdown: true,
        })
    }

    #[test]
    fn markdown_structure() {
        let items = vec!["one", "two"];
        let page = html! {
            <!DOCTYPE html>
            <html><head><title>"skipped"</title></head><body>
            <h1>"Title"</h1>
            <p>"Some " <strong>"bold"</strong> " and " <em>"soft"</em> " text," <br/> "next line."</p>
            <ul>{items.into_iter().map(|i| html! { <li>{i}</li> }).collect::<Vec<_>>()}</ul>
            <ol><li>"first" <ul><li>"nested"</li></ul></li><li>"second"</li></ol>
            <blockquote><p>"quoted"</p></blockquote>
            <p><a href="/docs">"the docs"</a> " " <img src="/cat.png" alt="a cat"/> " " <code>"a`b"</code></p>
            <pre><code>"fn main() {\n    1 * 2;\n}"</code></pre>
            <table><tr><th>"k"</th><th>"v"</th></tr><tr><td>"a|b"</td><td>{1}</td></tr></table>
            <hr/>
            <form><label>"Name"</label><input name="n"/><button>"Send"</button></form>
            <script>"alert(1)"</script>
            </body></html>
        };
        let expected = "# Title\n\n\
            Some **bold** and *soft* text,\\\nnext line.\n\n\
            - one\n- two\n\n\
            1. first\n\n   - nested\n2. second\n\n\
            > quoted\n\n\
            [the docs](/docs) ![a cat](/cat.png) ``a`b``\n\n\
            ```\nfn main() {\n    1 * 2;\n}\n```\n\n\
            | k | v |\n| --- | --- |\n| a\\|b | 1 |\n\n\
            ---\n\n\
            Action: **Send** `GET (current URL)`\n\nName\n\n- n (text)\n";
        assert_eq!(md(page), expected);
    }

    #[test]
    fn markdown_forms_read_as_actions() {
        let (id, admin, url) = (42, false, "javascript:alert(1)");
        let out = md(html! {
            <button>"Open menu"</button>
            <form method="post" action="/users/delete" data-agent-confirm="This deletes the account.">
                <input type="hidden" name="id" value={id}/>
                <label>"Reason"</label>
                <input name="reason" required/>
                <input type="password" name="password" value="hunter2" required={true}/>
                <input type="checkbox" name="admin" required={admin}/>
                <select name="plan"><option value="free">"Free"</option><option>"Pro"</option></select>
                <textarea name="note">"draft"</textarea>
                <input type="submit" value="ignored"/>
                <button type="button">"Cancel"</button>
                <button>"Delete"</button>
            </form>
            <form action={url}><input name="q"/></form>
            <form method="dialog"><button>"Close"</button></form>
        });
        let expected = "Action: **Delete** `POST /users/delete`\n\n\
            Ask a person before submitting: This deletes the account.\n\n\
            - id (hidden, value \"42\")\n\n\
            Reason\n\n\
            - reason (text, required)\n\
            - password (password, required)\n\
            - admin (checkbox)\n\
            - plan (one of: free, Pro)\n\
            - note (text, multiple lines)\n\n\
            Action: **Submit** `GET #`\n\n\
            - q (text)\n";
        assert_eq!(out, expected);
    }

    #[test]
    fn markdown_values_cannot_inject_markup() {
        let (evil, url) = ("# h [x](http://evil) <b> *a*", "javascript:alert(1)");
        let out = md(html! { <p>{evil}</p><p><a href={url}>{"t](http://evil)"}</a></p> });
        assert_eq!(
            out,
            "\\# h \\[x\\](http://evil) \\<b\\> \\*a\\*\n\n[t\\](http://evil)](#)\n"
        );
        // List markers only matter at the start of a line; control characters never pass.
        assert_eq!(
            md(html! { <p>{"- a - b\n1. c\u{0}\u{1}"}</p> }),
            "\\- a - b\n1\\. c\n"
        );
        // A URL cannot close the link early.
        assert_eq!(
            md(html! { <a href={"/a b)c"}>"x"</a> }),
            "[x](/a%20b%29c)\n"
        );
    }

    #[test]
    fn markdown_from_files_and_components() {
        let (name, link) = ("<b>Ada</b>", "javascript:alert(1)");
        let out = md(html_file!("tests/fixtures/sample.html"));
        // Entities are decoded, values escaped for Markdown, the URL filter still applies,
        // and nothing from <head>, <style> or <script> is left.
        assert!(
            out.starts_with("# Don't panic, \\<b\\>Ada\\</b\\> & co: 1 \\< 2\n\n[site](#)"),
            "{out}"
        );
        assert!(!out.contains("color") && !out.contains("console"), "{out}");
    }

    #[test]
    fn escaping_code_is_the_same_in_both_crates() {
        assert_eq!(
            include_str!("shared.rs"),
            include_str!("../macros/src/escape.rs")
        );
    }
}
