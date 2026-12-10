use std::collections::HashSet;

mod escape;

use escape::{decode_entities, escape, md_escape, md_url};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use rstml::{
    Parser, ParserConfig,
    node::{Node, NodeAttribute, NodeElement},
};
use syn::spanned::Spanned;

const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
/// Attributes whose dynamic values go through the URL scheme allowlist.
const URL_ATTRS: [&str; 9] = [
    "href",
    "xlink:href",
    "src",
    "action",
    "formaction",
    "poster",
    "cite",
    "data",
    "ping",
];

/// Why a dynamic value is refused for this attribute, when escaping cannot make it safe.
fn dynamic_refusal(element: &str, attr: &str, http_equiv: bool) -> Option<&'static str> {
    match (element, attr) {
        (_, "srcdoc") => Some(
            "a dynamic srcdoc is parsed as a whole HTML document after its entities are decoded, \
             so escaping does not protect it: use src with a URL",
        ),
        (_, "style") => Some(
            "a dynamic style attribute is CSS, which ramen cannot escape (and the default CSP \
             blocks it): use a class",
        ),
        (_, "http-equiv") => Some("http-equiv must be a literal"),
        ("meta", "content") if http_equiv => Some(
            "the content of a <meta http-equiv> must be a literal: a refresh URL there would \
             skip the URL allowlist",
        ),
        ("set" | "animate", "to" | "from" | "values" | "by") => Some(
            "SVG animation values can rewrite an href to javascript:, so they must be literals",
        ),
        _ => None,
    }
}

/// Markers in static Markdown text, resolved by `ramen::md` at render time:
/// a block boundary (blank line) and a hard line break.
const BREAK: &str = "\u{1}";
const LINE: &str = "\u{2}";

/// Elements that start and end a Markdown block.
const MD_BLOCK: [&str; 23] = [
    "p",
    "div",
    "section",
    "article",
    "main",
    "header",
    "footer",
    "nav",
    "aside",
    "fieldset",
    "legend",
    "label",
    "figure",
    "figcaption",
    "details",
    "summary",
    "dialog",
    "ul",
    "body",
    "html",
    "address",
    "dt",
    "dd",
];
/// Elements with nothing to read: left out of the Markdown output, content included.
const MD_SKIP: [&str; 11] = [
    "head", "script", "style", "template", "svg", "noscript", "iframe", "canvas", "video", "audio",
    "object",
];

/// How an element reads in Markdown: text before, text after, and the `ramen::md`
/// function that rewrites its rendered content, when the shape depends on it.
fn md_shape(name: &str, pre: bool) -> (&'static str, &'static str, Option<&'static str>) {
    match name {
        "h1" => ("\u{1}# ", BREAK, None),
        "h2" => ("\u{1}## ", BREAK, None),
        "h3" => ("\u{1}### ", BREAK, None),
        "h4" => ("\u{1}#### ", BREAK, None),
        "h5" => ("\u{1}##### ", BREAK, None),
        "h6" => ("\u{1}###### ", BREAK, None),
        "br" => (LINE, "", None),
        "hr" => ("\u{1}---\u{1}", "", None),
        "strong" | "b" => ("**", "**", None),
        "em" | "i" => ("*", "*", None),
        "a" => ("", "", Some("link")),
        "img" => ("", "", Some("image")),
        "li" => ("", "", Some("item")),
        "ol" => (BREAK, BREAK, Some("ordered")),
        "blockquote" => (BREAK, BREAK, Some("quote")),
        "pre" => (BREAK, BREAK, Some("fence")),
        "code" if !pre => ("", "", Some("code")),
        "table" => (BREAK, BREAK, Some("table")),
        "tr" => ("", "", Some("row")),
        "td" | "th" => ("", "", Some("cell")),
        // A form reads as an action an agent can submit: see `ramen::md::form`.
        "form" => (BREAK, BREAK, Some("form")),
        "input" | "select" | "textarea" | "option" | "button" => ("", "", Some(name_fn(name))),
        _ if MD_SKIP.contains(&name) => ("", "", Some("skip")),
        _ if MD_BLOCK.contains(&name) => (BREAK, BREAK, None),
        _ => ("", "", None),
    }
}

fn name_fn(name: &str) -> &'static str {
    match name {
        "input" => "input",
        "select" => "select",
        "textarea" => "textarea",
        "option" => "option",
        _ => "button",
    }
}

/// HTML whitespace rules: any run of whitespace reads as one space.
fn collapse(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

/// `html! { <p class="x">{name}</p> }` -> `ramen::Markup`.
///
/// Security rules enforced at compile time:
/// - `<script>` / `<style>` get the request CSP nonce; their body is static text.
/// - inline event handlers (`onclick=...`) do not compile.
/// - a hand-written `nonce` attribute does not compile.
#[proc_macro]
pub fn html(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand(input.into(), None).into()
}

/// `html_file!("templates/page.html")` -> `ramen::Markup`.
///
/// Compiles an HTML file with the same rules as [`html!`]. The path is relative to
/// the crate root (`CARGO_MANIFEST_DIR`). `{expr}` in the file is Rust, resolved in
/// the scope of the macro call, exactly as if the file were pasted there.
#[proc_macro]
pub fn html_file(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let path = syn::parse_macro_input!(input as syn::LitStr);
    let fail = |msg: String| syn::Error::new(path.span(), msg).to_compile_error().into();
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let full = std::path::Path::new(&root).join(path.value());
    let full = full.to_string_lossy().into_owned();
    let source = match std::fs::read_to_string(&full) {
        Ok(source) => source,
        Err(e) => return fail(format!("cannot read {full}: {e}")),
    };
    let tokens = match preprocess(&source)
        .and_then(|rust| rust.parse::<TokenStream>().map_err(|e| e.to_string()))
    {
        Ok(tokens) => tokens,
        Err(e) => return fail(format!("{}: {e}", path.value())),
    };
    let markup = expand(tokens, Some(&path));
    // Makes cargo rebuild when the file changes.
    quote!({ const _: &[u8] = ::core::include_bytes!(#full); #markup }).into()
}

/// `file` is the path literal of `html_file!`: errors are reported on it, and
/// static text is HTML source (already entity-encoded) rather than a Rust string.
fn expand(tokens: TokenStream, file: Option<&syn::LitStr>) -> TokenStream {
    let in_file = |e: &syn::Error| match file {
        Some(path) => syn::Error::new(path.span(), format!("{}: {e}", path.value())),
        None => e.clone(),
    };
    let config = ParserConfig::new()
        .always_self_closed_elements(HashSet::from(VOID))
        .raw_text_elements(HashSet::from(["script", "style"]));
    let nodes = match Parser::new(config).parse_simple(tokens) {
        Ok(nodes) => nodes,
        Err(e) => return in_file(&e).to_compile_error(),
    };
    let mut errors = Vec::new();
    let markup = closure(&nodes, &mut errors, file.is_some());
    let errors = errors.iter().map(|e| in_file(e).to_compile_error());
    quote!({ #(#errors)* #markup })
}

/// Turns an HTML file into the token form `html!` accepts: text and `<script>` /
/// `<style>` bodies become string literals, comments are dropped, `{...}` stays Rust.
fn preprocess(src: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = src;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            let end = after.find("-->").ok_or("unterminated <!-- comment")?;
            rest = &after[end + 3..];
        } else if rest.starts_with('{') {
            let end = block_end(rest)?;
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        } else if is_tag_start(rest) {
            let end = tag(rest, &mut out)?;
            let name: String = rest[1..end]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            let self_closed = rest[..end].ends_with("/>");
            rest = &rest[end..];
            if (name == "script" || name == "style") && !self_closed {
                let close = format!("</{name}");
                let end = rest
                    .to_ascii_lowercase()
                    .find(&close)
                    .ok_or(format!("<{name}> is never closed"))?;
                if !rest[..end].trim().is_empty() {
                    out.push_str(&format!("{:?}", &rest[..end]));
                }
                rest = &rest[end..];
            }
        } else {
            let end = (1..rest.len())
                .find(|&i| {
                    rest.is_char_boundary(i)
                        && (rest[i..].starts_with('{') || is_tag_start(&rest[i..]))
                })
                .unwrap_or(rest.len());
            out.push_str(&format!(" {:?} ", &rest[..end]));
            rest = &rest[end..];
        }
    }
    Ok(out)
}

/// `<` only opens a tag when a name, `/` or `!` follows; `a < b` is text.
fn is_tag_start(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next() == Some('<')
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!')
}

/// Copies one tag to `out`, re-quoting attribute values as Rust strings. Returns its length.
fn tag(s: &str, out: &mut String) -> Result<usize, String> {
    let mut i = 0;
    while i < s.len() {
        let c = s[i..].chars().next().unwrap();
        match c {
            '>' => {
                out.push('>');
                return Ok(i + 1);
            }
            '"' | '\'' => {
                let len = s[i + 1..].find(c).ok_or("unterminated attribute value")?;
                out.push_str(&format!("{:?}", &s[i + 1..i + 1 + len]));
                i += len + 2;
            }
            '{' => {
                let len = block_end(&s[i..])?;
                out.push_str(&s[i..i + len]);
                i += len;
            }
            c => {
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    Err("unterminated tag".into())
}

/// Length of the `{...}` Rust block at the start of `s`, skipping string literals.
fn block_end(s: &str) -> Result<usize, String> {
    let (mut depth, mut in_str, mut escaped) = (0usize, false, false);
    for (i, c) in s.char_indices() {
        if in_str {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_str = false,
                _ => {}
            }
        } else {
            match c {
                '"' => in_str = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(i + 1);
                    }
                }
                _ => {}
            }
        }
    }
    Err("unbalanced { in template".into())
}

fn closure(nodes: &[Node], errors: &mut Vec<syn::Error>, file: bool) -> TokenStream {
    let mut out = Out {
        stmts: Vec::new(),
        lit: String::new(),
        md: String::new(),
        errors,
        file,
        pre: false,
        skip: 0,
        vars: 0,
        size: 0,
    };
    out.nodes(nodes);
    out.flush();
    let (stmts, size) = (out.stmts, out.size);
    // One size per template, shared by its renders: the buffer is reserved once.
    quote!({
        static __RAMEN_SIZE: ::std::sync::atomic::AtomicUsize =
            ::std::sync::atomic::AtomicUsize::new(#size);
        ::ramen::Markup::sized(
            &__RAMEN_SIZE,
            move |__ramen_buf: &mut ::std::string::String, __ramen_ctx: &::ramen::Ctx| { #(#stmts)* },
        )
    })
}

/// Statements of one render closure. Static output is kept as a pair, HTML and
/// Markdown, and adjacent pieces are merged into one call.
struct Out<'e> {
    stmts: Vec<TokenStream>,
    lit: String,
    md: String,
    errors: &'e mut Vec<syn::Error>,
    /// Template comes from an HTML file: static text is HTML source, written as-is.
    file: bool,
    /// Inside `<pre>`: whitespace is content.
    pre: bool,
    /// Depth of elements left out of the Markdown output.
    skip: usize,
    /// Counter for the names of the `let start = buf.len()` variables.
    vars: usize,
    /// Bytes of static HTML: the first guess at the size of a render.
    size: usize,
}

impl Out<'_> {
    fn flush(&mut self) {
        if self.lit.is_empty() && self.md.is_empty() {
            return;
        }
        let (html, md) = (std::mem::take(&mut self.lit), std::mem::take(&mut self.md));
        self.size += html.len();
        let write = format_ident!("{}", if self.pre { "lit_verbatim" } else { "lit" });
        self.stmts
            .push(quote!(::ramen::md::#write(__ramen_buf, __ramen_ctx, #html, #md);));
    }

    fn dynamic(&mut self, stmt: TokenStream) {
        self.flush();
        self.stmts.push(stmt);
    }

    fn md_push(&mut self, s: &str) {
        if self.skip == 0 {
            self.md.push_str(s);
        }
    }

    /// Static text: `html` is written as-is, `plain` is its unescaped content.
    fn text(&mut self, html: &str, plain: &str) {
        self.lit.push_str(html);
        if self.skip > 0 {
            return;
        }
        let plain = if self.pre {
            plain.to_string()
        } else {
            collapse(plain)
        };
        // ponytail: what a previous `{value}` left on the line is unknown here, so
        // text right after one counts as a line start and may get a spare backslash.
        let line_start = self.md.is_empty() || self.md.ends_with(['\u{1}', '\u{2}', '\n']);
        md_escape(&plain, line_start, &mut self.md);
    }

    fn nodes(&mut self, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Element(el) => self.element(el),
                Node::Fragment(f) => self.nodes(&f.children),
                Node::Text(t) if self.file => {
                    let source = t.value_string();
                    self.text(&source, &decode_entities(&source));
                }
                Node::Text(t) => {
                    let (plain, mut html) = (t.value_string(), String::new());
                    escape(&plain, &mut html);
                    self.text(&html, &plain);
                }
                // Unquoted text is HTML source as the developer wrote it (entities included).
                Node::RawText(t) => {
                    let source = t.to_string_best();
                    self.text(&source, &decode_entities(&source));
                }
                Node::Doctype(d) => {
                    self.lit.push_str("<!DOCTYPE ");
                    self.lit.push_str(&d.value.to_token_stream_string());
                    self.lit.push('>');
                }
                Node::Block(b) => self.dynamic(
                    quote!(#[allow(unused_braces)] ::ramen::Render::render_to(#b, __ramen_buf, __ramen_ctx);),
                ),
                Node::Comment(_) | Node::Custom(_) => {}
            }
        }
    }

    fn element(&mut self, el: &NodeElement<rstml::Infallible>) {
        let name = el.name().to_string();
        let is_component = name
            .rsplit("::")
            .next()
            .and_then(|s| s.chars().next())
            .is_some_and(char::is_uppercase);
        if is_component {
            return self.component(el);
        }

        // Markdown: opening text, then remember where the content starts so the
        // `ramen::md` function can rewrite it once it is rendered.
        let (md_open, md_close, rewrite) = md_shape(&name, self.pre);
        self.md_push(md_open);
        let start = rewrite.map(|function| {
            self.vars += 1;
            let var = format_ident!("__ramen_start{}", self.vars);
            self.dynamic(quote!(let #var = __ramen_buf.len();));
            (format_ident!("{function}"), var)
        });
        let skipped = rewrite == Some("skip");
        if skipped {
            self.skip += 1;
        }

        self.lit.push('<');
        self.lit.push_str(&name);
        let http_equiv = el.attributes().iter().any(|a| {
            matches!(a, NodeAttribute::Attribute(a) if a.key.to_string().eq_ignore_ascii_case("http-equiv"))
        });
        for attr in el.attributes() {
            let NodeAttribute::Attribute(attr) = attr else {
                self.errors.push(syn::Error::new(
                    attr.span(),
                    "attribute blocks are not supported",
                ));
                continue;
            };
            let key = attr.key.to_string();
            let lower = key.to_ascii_lowercase();
            // The only attributes Markdown keeps: where a link goes, what an image is.
            let part = match (name.as_str(), lower.as_str()) {
                ("a", "href") => 'h',
                ("img", "src") => 's',
                ("img", "alt") => 'a',
                ("form", "action") => 'u',
                ("form", "method") => 'm',
                ("form", "data-agent-confirm") => 'c',
                ("input" | "select" | "textarea" | "button", "name") => 'n',
                ("input" | "button", "type") => 'y',
                ("input" | "select" | "textarea", "required") => 'r',
                ("input", "value") => 'v',
                ("option", "value") => 'o',
                _ => '\0',
            };
            if lower.starts_with("on") {
                self.errors.push(syn::Error::new(
                    attr.key.span(),
                    "inline event handlers are blocked by the CSP: use a <script> and addEventListener",
                ));
            } else if lower == "nonce" {
                self.errors.push(syn::Error::new(
                    attr.key.span(),
                    "the nonce is injected by ramen, do not set it by hand",
                ));
            } else if let Some(value) = attr.value_literal_string() {
                if part != '\0' {
                    let plain = if self.file {
                        decode_entities(&value).into_owned()
                    } else {
                        value.clone()
                    };
                    let mut piece = format!("\0{part}");
                    if matches!(part, 'h' | 's' | 'u') {
                        md_url(&plain, &mut piece);
                    } else {
                        md_escape(&plain, false, &mut piece);
                    }
                    self.md_push(&piece);
                }
                self.lit.push(' ');
                self.lit.push_str(&key);
                self.lit.push_str("=\"");
                if self.file {
                    // Already HTML source; only the delimiter must not appear.
                    self.lit.push_str(&value.replace('"', "&quot;"));
                } else {
                    escape(&value, &mut self.lit);
                }
                self.lit.push('"');
            } else if let Some(value) = attr.value() {
                if let Some(reason) = dynamic_refusal(&name, &lower, http_equiv) {
                    self.errors.push(syn::Error::new(attr.key.span(), reason));
                }
                let is_url = URL_ATTRS.contains(&lower.as_str());
                self.dynamic(
                    quote!(#[allow(unused_braces)] ::ramen::md::attr(#value, #key, #is_url, #part, __ramen_buf, __ramen_ctx);),
                );
            } else {
                if part != '\0' {
                    self.md_push(&format!("\0{part}"));
                }
                self.lit.push(' ');
                self.lit.push_str(&key);
            }
        }
        if name == "script" || name == "style" {
            self.lit.push_str(" nonce=\"");
            self.dynamic(quote!(::ramen::escape(&__ramen_ctx.nonce, __ramen_buf);));
            self.lit.push('"');
        }
        self.lit.push('>');
        // Separates the attribute pieces from the content.
        if matches!(
            name.as_str(),
            "a" | "form" | "textarea" | "option" | "button"
        ) {
            self.md_push("\0t");
        }
        if !VOID.contains(&name.as_str()) {
            if name == "script" || name == "style" {
                self.raw_body(&name, &el.children);
            } else if name == "pre" {
                self.flush();
                self.pre = true;
                self.nodes(&el.children);
                self.flush();
                self.pre = false;
            } else {
                self.nodes(&el.children);
            }
            self.lit.push_str("</");
            self.lit.push_str(&name);
            self.lit.push('>');
        }

        if skipped {
            self.skip -= 1;
        }
        if let Some((function, var)) = start {
            self.dynamic(quote!(::ramen::md::#function(__ramen_buf, __ramen_ctx, #var);));
        }
        self.md_push(md_close);
    }

    /// Body of `<script>` / `<style>`: a string literal (recommended, any JS/CSS fits in a
    /// Rust string) or bare source. Written as-is, HTML escaping does not apply there.
    fn raw_body(&mut self, name: &str, children: &[Node]) {
        for child in children {
            let Node::RawText(text) = child else { continue };
            let body = match syn::parse_str::<syn::LitStr>(&text.to_token_stream_string()) {
                Ok(lit) => lit.value(),
                Err(_) => text.to_string_best(),
            };
            if body.to_ascii_lowercase().contains(&format!("</{name}")) {
                self.errors.push(syn::Error::new(
                    text.span(),
                    format!(
                        "a <{name}> body cannot contain \"</{name}\": it would close the element"
                    ),
                ));
            }
            self.lit.push_str(&body);
        }
    }

    /// `<Button variant="ghost">Save</Button>` ->
    /// `Button { variant: "ghost".into(), children: html!{Save}, ..Default::default() }.render()`
    fn component(&mut self, el: &NodeElement<rstml::Infallible>) {
        let path = el.name();
        let mut fields = Vec::new();
        for attr in el.attributes() {
            let NodeAttribute::Attribute(attr) = attr else {
                self.errors.push(syn::Error::new(
                    attr.span(),
                    "attribute blocks are not supported",
                ));
                continue;
            };
            let key = &attr.key;
            fields.push(match attr.value() {
                Some(value) => quote!(#key: ::core::convert::Into::into(#value),),
                None => quote!(#key: true,),
            });
        }
        // Indentation between tags in an HTML file is not content.
        let blank = |n: &Node| matches!(n, Node::Text(t) if t.value_string().trim().is_empty());
        if !el.children.iter().all(blank) {
            let children = closure(&el.children, self.errors, self.file);
            fields.push(quote!(children: #children,));
        }
        self.dynamic(
            quote!(#[allow(unused_braces, clippy::needless_update)] ::ramen::Render::render_to(
            #path { #(#fields)* ..::core::default::Default::default() }.render(),
            __ramen_buf,
            __ramen_ctx,
        );),
        );
    }
}
