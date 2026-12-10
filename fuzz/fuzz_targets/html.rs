//! Any string, put in element content, an attribute and a link, comes out as
//! exactly the template's markup with the value escaped; a link the browser
//! would run (any scheme but http, https, mailto, tel) becomes `#`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ramen::{Ctx, escape, html};

/// The scheme as a browser reads it: leading C0 controls and spaces stripped,
/// tabs and newlines removed anywhere, case folded.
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

fuzz_target!(|s: &str| {
    let out = html! { <p title={s}>{s}</p><a href={s}>"x"</a> }.render(&Ctx::default());
    let mut e = String::new();
    escape(s, &mut e);
    // Checked on its own, so a broken `escape` cannot also break the reference.
    assert!(!e.contains(['<', '>', '"', '\'']), "{s:?} escaped as {e:?}");
    let kept = format!("<p title=\"{e}\">{e}</p><a href=\"{e}\">x</a>");
    let dropped = format!("<p title=\"{e}\">{e}</p><a href=\"#\">x</a>");
    assert!(out == kept || out == dropped, "{s:?} -> {out:?}");
    if out == kept
        && let Some(scheme) = browser_scheme(s)
    {
        assert!(
            ["http", "https", "mailto", "tel"].contains(&scheme.as_str()),
            "{s:?} kept as a {scheme:?} link"
        );
    }
});
