//! Differential tests: what ramen writes is read back by a WHATWG-compliant HTML
//! tokenizer (html5gum), the way a browser would see it. For thousands of hostile
//! values, the tokens must be exactly the template's: same tags, same attributes,
//! and every value back as text or as an attribute value, never as markup.
//!
//! The property tests in `src/props.rs` check the escaping functions themselves;
//! these check the result where it matters, in the parser.

use html5gum::{Token, Tokenizer};
use ramen::{Ctx, Json, Markup, html};

/// What the tokenizer saw, without spans and parse errors. Adjacent text is merged.
#[derive(Debug, PartialEq)]
enum Tok {
    Start(String, Vec<(String, String)>),
    End(String),
    Text(String),
}

fn utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn tokens(html: &str) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::new();
    for token in Tokenizer::new(html) {
        match token.unwrap() {
            Token::StartTag(tag) => {
                let attrs = tag
                    .attributes
                    .iter()
                    .map(|(name, value)| (utf8(name), utf8(value)))
                    .collect();
                out.push(Tok::Start(utf8(&tag.name), attrs));
            }
            Token::EndTag(tag) => out.push(Tok::End(utf8(&tag.name))),
            Token::String(s) => match out.last_mut() {
                Some(Tok::Text(text)) => text.push_str(&utf8(&s)),
                _ => out.push(Tok::Text(utf8(&s))),
            },
            // Parse errors (a control character in the input, say) do not change
            // the structure, which is what is compared.
            Token::Error(_) => {}
            other => panic!("unexpected token {other:?} in {html:?}"),
        }
    }
    out
}

/// What the HTML input stream does to any text before tokenizing: line endings are
/// normalised; NUL becomes U+FFFD in attribute values. Applied to both sides.
fn norm(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace(['\r'], "\n")
        .replace('\0', "\u{fffd}")
}

fn start(name: &str, attrs: &[(&str, &str)]) -> Tok {
    let mut attrs: Vec<(String, String)> = attrs
        .iter()
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect();
    attrs.sort(); // html5gum keeps attributes in a BTreeMap
    Tok::Start(name.into(), attrs)
}

fn text(s: &str) -> Tok {
    Tok::Text(s.into())
}

fn end(name: &str) -> Tok {
    Tok::End(name.into())
}

/// Text tokens and attribute values normalised, empty text dropped.
fn normalised(toks: Vec<Tok>) -> Vec<Tok> {
    toks.into_iter()
        .filter(|t| !matches!(t, Tok::Text(s) if s.is_empty()))
        .map(|t| match t {
            Tok::Text(s) => Tok::Text(norm(&s)),
            Tok::Start(n, a) => Tok::Start(n, a.into_iter().map(|(k, v)| (k, norm(&v))).collect()),
            end => end,
        })
        .collect()
}

fn check(markup: Markup<'_>, expected: Vec<Tok>, value: &str) {
    let html = markup.render(&Ctx::default());
    assert_eq!(
        normalised(tokens(&html)),
        normalised(expected),
        "value {value:?} rendered as {html:?}"
    );
}

const TOKENS: &[&str] = &[
    "<",
    ">",
    "&",
    "\"",
    "'",
    "=",
    "/",
    "`",
    " ",
    "\t",
    "\n",
    "\r",
    "\0",
    "\u{1}",
    "\u{c}",
    "<script>",
    "</script>",
    "</p>",
    "<p>",
    "<!--",
    "-->",
    "<![CDATA[",
    "<?xml",
    "<!DOCTYPE",
    "&lt;",
    "&amp;",
    "&#60;",
    "&#x3c;",
    "&quot;",
    "&nbsp",
    "&notin;",
    "javascript:",
    "data:",
    "onerror=",
    "x",
    "é",
    "🍜",
    "\u{feff}",
];

struct Rng(u64);

impl Rng {
    fn string(&mut self) -> String {
        let mut next = || {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        };
        let len = next() % 10;
        (0..len)
            .map(|_| TOKENS[(next() % TOKENS.len() as u64) as usize])
            .collect()
    }
}

fn each(n: usize, mut f: impl FnMut(&str)) {
    for t in TOKENS {
        f(t);
    }
    let mut rng = Rng(0x0dd5_eed5_1234_5678);
    for _ in 0..n {
        f(&rng.string());
    }
}

#[test]
fn content_and_attributes_round_trip_through_the_tokenizer() {
    each(10_000, |s| {
        check(
            html! { <p title={s} class="x">{s}</p> },
            vec![
                start("p", &[("title", s), ("class", "x")]),
                text(s),
                end("p"),
            ],
            s,
        );
    });
}

#[test]
fn form_values_round_trip() {
    each(5_000, |s| {
        check(
            html! { <input name="q" value={s} /><textarea name="t">{s}</textarea> },
            vec![
                start("input", &[("name", "q"), ("value", s)]),
                start("textarea", &[("name", "t")]),
                text(s),
                end("textarea"),
            ],
            s,
        );
    });
}

#[test]
fn nested_markup_and_lists_keep_their_shape() {
    each(3_000, |s| {
        let items: Vec<Markup<'_>> = (0..3).map(|_| html! { <li data-v={s}>{s}</li> }).collect();
        let mut expected = vec![start("ul", &[("id", "l")])];
        for _ in 0..3 {
            expected.extend([start("li", &[("data-v", s)]), text(s), end("li")]);
        }
        expected.push(end("ul"));
        check(html! { <ul id="l">{items}</ul> }, expected, s);
    });
}

#[test]
fn absent_values_leave_no_attribute() {
    each(1_000, |s| {
        check(
            html! { <p hidden={false} title={None::<&str>} lang={Some(s)}>{Some(s)}</p> },
            vec![start("p", &[("lang", s)]), text(s), end("p")],
            s,
        );
    });
}

/// The scheme as a browser reads it: leading C0 controls and spaces stripped, tabs
/// and newlines removed anywhere, case folded.
fn browser_scheme(url: &str) -> Option<String> {
    let cleaned: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let (scheme, _) = cleaned.split_once(':')?;
    let valid = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then(|| scheme.to_ascii_lowercase())
}

#[test]
fn links_the_browser_would_run_never_reach_it() {
    each(20_000, |s| {
        let html = html! { <a href={s}>"x"</a> }.render(&Ctx::default());
        let toks = tokens(&html);
        let Some(Tok::Start(name, attrs)) = toks.first() else {
            panic!("{s:?} -> {html:?}")
        };
        assert_eq!(name, "a");
        assert_eq!(attrs.len(), 1, "{s:?} -> {html:?}");
        // The href the browser gets: the value untouched, or `#`.
        let href = &attrs[0].1;
        assert!(norm(href) == norm(s) || href == "#", "{s:?} -> {html:?}");
        if let Some(scheme) = browser_scheme(href)
            && !["http", "https", "mailto", "tel"].contains(&scheme.as_str())
        {
            panic!("{s:?} reached the browser as a {scheme:?} link: {html:?}");
        }
    });
}

#[test]
fn json_blocks_are_one_text_token() {
    each(5_000, |s| {
        let html = html! { <div>{Json("data", s)}</div> }.render(&Ctx::default());
        let toks = normalised(tokens(&html));
        // Whatever the parser's state inside <script>, no `<` means no tag.
        assert!(
            matches!(&toks[..], [Tok::Start(div, _), Tok::Start(script, _), rest @ .., Tok::End(e1), Tok::End(e2)]
                if div == "div" && script == "script" && e1 == "script" && e2 == "div"
                    && rest.iter().all(|t| matches!(t, Tok::Text(_)))),
            "{s:?} -> {html:?}"
        );
    });
}
