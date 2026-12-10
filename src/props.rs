//! Property tests: thousands of generated hostile inputs against the invariants the
//! security model rests on. No dependency: a seeded xorshift picks tokens, so a
//! failure prints the input and replays identically.

use crate::shared::{decode_entities, escape, md_escape, md_unescape};
use crate::{Ctx, DataImage, Json, Raw, html, safe_url};

/// Pieces that matter to HTML, URLs and Markdown, plus some ordinary text.
const TOKENS: &[&str] = &[
    "<",
    ">",
    "&",
    "\"",
    "'",
    "=",
    "/",
    "?",
    "#",
    ":",
    ";",
    " ",
    "\t",
    "\n",
    "\r",
    "\0",
    "\u{1}",
    "\u{1f}",
    "\u{7f}",
    "\u{a0}",
    "\u{feff}",
    "javascript",
    "JaVaScRiPt",
    "data",
    "vbscript",
    "http",
    "https",
    "mailto",
    "tel",
    "file",
    "alert(1)",
    "&#58;",
    "&lt;",
    "&amp;",
    "&quot;",
    "<script>",
    "</script>",
    "<!--",
    "-->",
    "]]>",
    "[",
    "]",
    "(",
    ")",
    "*",
    "_",
    "`",
    "|",
    "~",
    "\\",
    "-",
    "+",
    "1",
    "42",
    ".",
    "a",
    "é",
    "日本",
    "🍜",
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn string(&mut self) -> String {
        let len = self.next() % 12;
        (0..len)
            .map(|_| TOKENS[(self.next() % TOKENS.len() as u64) as usize])
            .collect()
    }
}

/// Runs `check` on `n` generated strings, plus every token alone.
fn each(n: usize, mut check: impl FnMut(&str)) {
    for t in TOKENS {
        check(t);
    }
    let mut rng = Rng(0x5eed_1234_abcd_ef01);
    for _ in 0..n {
        check(&rng.string());
    }
}

fn ctx() -> Ctx {
    Ctx {
        nonce: "N".into(),
        markdown: false,
    }
}

fn esc(s: &str) -> String {
    let mut out = String::new();
    escape(s, &mut out);
    out
}

#[test]
fn escaped_text_has_no_markup_and_round_trips() {
    each(20_000, |s| {
        let out = esc(s);
        assert!(!out.contains(['<', '>', '"', '\'']), "{s:?} -> {out:?}");
        // Every & starts one of the five entities escape writes.
        for (i, _) in out.match_indices('&') {
            let rest = &out[i..];
            assert!(
                ["&amp;", "&lt;", "&gt;", "&quot;", "&#39;"]
                    .iter()
                    .any(|e| rest.starts_with(e)),
                "{s:?} -> {out:?}"
            );
        }
        assert_eq!(decode_entities(&out), s, "round trip of {s:?}");
    });
}

#[test]
fn values_in_content_and_attributes_cannot_break_out() {
    each(5_000, |s| {
        let e = esc(s);
        let text = html! { <p>{s}</p> }.render(&ctx());
        assert_eq!(text, format!("<p>{e}</p>"));
        let attr = html! { <p title={s} class="x"></p> }.render(&ctx());
        assert_eq!(attr, format!(r#"<p title="{e}" class="x"></p>"#));
        // Owned strings, options and lists take the same path.
        let many = html! { <p>{vec![s.to_owned(), s.to_owned()]}{Some(s)}</p> }.render(&ctx());
        assert_eq!(many, format!("<p>{e}{e}{e}</p>"));
    });
}

/// The scheme as a browser sees it: leading C0 controls and spaces stripped, tabs and
/// newlines removed anywhere, case folded.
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
fn no_url_a_browser_would_run_gets_through() {
    each(50_000, |s| {
        let kept = safe_url(s);
        if let Some(scheme) = browser_scheme(s)
            && !["http", "https", "mailto", "tel"].contains(&scheme.as_str())
        {
            assert!(!kept, "{s:?} has scheme {scheme:?} and was kept");
        }
        let out = html! { <a href={s}>"x"</a> }.render(&ctx());
        let expected = if kept { esc(s) } else { "#".into() };
        assert_eq!(out, format!(r#"<a href="{expected}">x</a>"#), "{s:?}");
    });
}

#[test]
fn every_url_attribute_is_filtered() {
    let bad = "javascript:alert(1)";
    let all = [
        html! { <a href={bad}></a> },
        html! { <img src={bad} /> },
        html! { <form action={bad}></form> },
        html! { <button formaction={bad}></button> },
        html! { <video poster={bad}></video> },
        html! { <q cite={bad}></q> },
        html! { <object data={bad}></object> },
        html! { <a ping={bad}></a> },
        html! { <svg><a xlink:href={bad}></a></svg> },
    ];
    for m in all {
        let out = m.render(&ctx());
        assert!(!out.contains("javascript"), "{out}");
        assert!(out.contains(r##"="#""##), "{out}");
    }
}

/// True when every Markdown-special character in `md` is backslash-escaped.
fn inert(md: &str) -> bool {
    let mut chars = md.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' | '#' | '~' => return false,
            _ => {}
        }
    }
    true
}

#[test]
fn markdown_escaping_is_inert_and_reversible() {
    each(20_000, |s| {
        for line_start in [true, false] {
            let mut out = String::new();
            md_escape(s, line_start, &mut out);
            assert!(inert(&out), "{s:?} -> {out:?}");
            assert!(
                !out.chars()
                    .any(|c| c.is_control() && c != '\n' && c != '\t'),
                "{s:?} -> {out:?}"
            );
            let kept: String = s
                .chars()
                .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
                .collect();
            assert_eq!(md_unescape(&out), kept, "{s:?} -> {out:?}");
        }
    });
}

#[test]
fn values_cannot_add_structure_to_the_markdown_rendering() {
    let md = Ctx {
        nonce: String::new(),
        markdown: true,
    };
    each(5_000, |s| {
        // A value is a value: no link, heading, list, emphasis or HTML can come out of it.
        let out = html! { <p>"Note: " {s}</p> }.render(&md);
        let body = out.trim_end().strip_prefix("Note:").unwrap_or(&out);
        assert!(inert(body), "{s:?} -> {out:?}");
    });
}

#[test]
fn raw_is_the_only_way_to_write_markup() {
    let out = html! { <div>{Raw("<b>ok</b>")}{"<b>no</b>"}</div> }.render(&ctx());
    assert_eq!(out, "<div><b>ok</b>&lt;b&gt;no&lt;/b&gt;</div>");
}

#[test]
fn scripts_and_styles_always_carry_the_request_nonce() {
    for nonce in ["", "abc", "0123456789abcdef0123456789abcdef", "\"><x"] {
        let c = Ctx {
            nonce: nonce.into(),
            markdown: false,
        };
        let out = html! { <script>"a()"</script><style>"p{}"</style><script src="/x.js"></script> }
            .render(&c);
        let attr = format!(r#"nonce="{}""#, esc(nonce));
        assert_eq!(out.matches(&attr).count(), 3, "{out}");
    }
}

#[test]
fn numbers_and_chars_render_like_display() {
    let floats = [
        0.0,
        -0.0,
        1.5,
        -2.25,
        1e300,
        -1e-300,
        f64::MAX,
        f64::MIN_POSITIVE,
        f64::NAN,
        f64::INFINITY,
    ];
    for x in floats {
        assert_eq!(
            html! { <p data-x={x}>{x}</p> }.render(&ctx()),
            format!(r#"<p data-x="{x}">{x}</p>"#)
        );
    }
    for n in [0i128, -1, i128::MIN, i128::MAX] {
        assert_eq!(html! { <p>{n}</p> }.render(&ctx()), format!("<p>{n}</p>"));
    }
    assert_eq!(
        html! { <p>{u128::MAX}{usize::MAX}{-7i8}</p> }.render(&ctx()),
        format!("<p>{}{}-7</p>", u128::MAX, usize::MAX)
    );
    for c in ['a', '<', '"', '\'', '&', 'é', '🍜'] {
        assert_eq!(
            html! { <p title={c}>{c}</p> }.render(&ctx()),
            format!(r#"<p title="{e}">{e}</p>"#, e = esc(&c.to_string()))
        );
    }
}

/// Base64 decoding, written apart from the encoder it checks.
fn unbase64(s: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {c}"),
    };
    let mut out = Vec::new();
    for quad in s.as_bytes().chunks(4) {
        assert_eq!(quad.len(), 4, "{s}");
        let pad = quad.iter().filter(|&&c| c == b'=').count();
        let n = quad[..4 - pad]
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &c)| n | (value(c) as u32) << (18 - 6 * i));
        out.extend(&n.to_be_bytes()[1..4 - pad]);
    }
    out
}

#[test]
fn data_images_encode_their_bytes_and_their_type() {
    let mut rng = Rng(0x1ce_cafe);
    let signatures: [(&[u8], &str); 4] = [
        (b"\x89PNG\r\n\x1a\n", "png"),
        (b"\xff\xd8\xff\xe0", "jpeg"),
        (b"GIF89a", "gif"),
        (b"RIFF\0\0\0\0WEBPVP8 ", "webp"),
    ];
    for i in 0..4_000 {
        let (signature, mime) = signatures[i % 4];
        let mut bytes = signature.to_vec();
        bytes.extend((0..rng.next() % 40).map(|_| rng.next() as u8));
        let url = DataImage::encode(&bytes).unwrap().0;
        let data = url
            .strip_prefix(&format!("data:image/{mime};base64,"))
            .unwrap_or_else(|| panic!("{url}"));
        assert_eq!(unbase64(data), bytes, "{url}");
        let src = url.as_str();
        let out = html! { <img src={DataImage(src)} /> }.render(&ctx());
        assert_eq!(out, format!("<img src=\"{url}\">"));
    }
    for other in [
        &b"<svg onload=alert(1)>"[..],
        b"<?xml",
        b"%PDF",
        b"",
        b"\x89PN",
    ] {
        assert!(DataImage::encode(other).is_none(), "{other:?}");
    }
}

#[test]
fn only_base64_raster_images_pass_as_data_images() {
    let ok = "data:image/png;base64,iVBORw0KGgo=";
    let out = html! { <img src={DataImage(ok)} /> }.render(&ctx());
    assert_eq!(out, format!("<img src=\"{ok}\">"));
    for refused in [
        "data:image/svg+xml;base64,PHN2Zz4=",
        "data:image/svg+xml,<svg onload=alert(1)>",
        "data:text/html;base64,PHNjcmlwdD4=",
        "DATA:image/png;base64,iVBORw0KGgo=",
        " data:image/png;base64,iVBORw0KGgo=",
        "data:image/png,iVBORw0KGgo=",
        "data:image/png;base64,iVBO Rw0KGgo=",
        "data:image/png;base64,\"><script>",
        "data:image/pngx;base64,AAAA",
        "javascript:alert(1)",
        "https://example.com/a.png",
    ] {
        let out = html! { <img src={DataImage(refused)} /> }.render(&ctx());
        assert_eq!(out, r##"<img src="#">"##, "{refused}");
    }
    each(20_000, |s| {
        let url = format!("data:image/png;base64,{s}");
        let given = url.as_str();
        let out = html! { <img src={DataImage(given)} /> }.render(&ctx());
        let src = out
            .strip_prefix("<img src=\"")
            .unwrap()
            .strip_suffix("\">")
            .unwrap();
        assert!(src == "#" || src == url, "{s:?} -> {out}");
        assert!(!src.contains(['"', '<', '>', '&', ' ']), "{s:?} -> {out}");
    });
}

#[test]
fn data_images_stay_out_of_the_markdown_rendering() {
    let md = Ctx {
        nonce: String::new(),
        markdown: true,
    };
    let url = "data:image/png;base64,iVBORw0KGgo=";
    let out = html! { <p><img src={DataImage(url)} alt="Avatar" /></p> }.render(&md);
    assert_eq!(out.trim(), "Avatar");
}

#[test]
fn json_cannot_leave_its_script_block() {
    each(20_000, |s| {
        let out = html! { <div>{Json(s, s)}</div> }.render(&ctx());
        let rest = out
            .strip_prefix("<div><script type=\"application/json\" id=\"")
            .unwrap_or_else(|| panic!("{s:?} -> {out}"));
        let (id, rest) = rest.split_once("\">").unwrap();
        assert_eq!(decode_entities(id), s, "{out}");
        let body = rest.strip_suffix("</script></div>").unwrap();
        // Nothing that can end or bend the block, and the same text once read.
        assert!(!body.contains(['<', '>']), "{s:?} -> {out}");
        let read = body
            .replace("\\u003c", "<")
            .replace("\\u003e", ">")
            .replace("\\u0026", "&");
        assert_eq!(read, s, "{out}");
    });
    let md = Ctx {
        nonce: String::new(),
        markdown: true,
    };
    let out = html! { <p>"Data" {Json("d", "{}")}</p> }.render(&md);
    assert_eq!(out.trim(), "Data");
}
