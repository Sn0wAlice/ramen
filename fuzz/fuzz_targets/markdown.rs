//! Any string rendered for an AI agent (`Accept: text/markdown`) stays text: no
//! link, heading, list, emphasis, code or HTML comes out of it.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ramen::{Ctx, html};

/// No unescaped Markdown or HTML syntax character.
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

fuzz_target!(|s: &str| {
    let md = Ctx {
        nonce: String::new(),
        markdown: true,
    };
    let out = html! { <p>"Note: " {s}</p> }.render(&md);
    let body = out.trim_end().strip_prefix("Note:").unwrap_or(&out);
    assert!(inert(body), "{s:?} -> {out:?}");
    // The other shapes a value can take must not panic either.
    let _ = html! { <ul><li><a href={s}>{s}</a></li></ul><pre><code>{s}</code></pre> }.render(&md);
});
