//! Kani proof: checks a property for *every* input up to a few bytes, not a
//! random sample. Run with `cargo kani --lib --no-default-features`.
//! ponytail: only `safe_url`, on ASCII up to 6 bytes. `escape` and `md_escape`
//! write into a `String`, and CBMC times out on those copies even at 2 bytes;
//! they rely on the property tests and the fuzzers. Add them if Kani's heap
//! model gets faster, or with a `kani::stub` for `push_str`.

use crate::safe_url;

/// Any ASCII string of at most `N` bytes.
fn any_ascii<const N: usize>(buf: &mut [u8; N]) -> &str {
    *buf = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= N && buf[..len].is_ascii());
    // SAFETY: ASCII is valid UTF-8.
    unsafe { std::str::from_utf8_unchecked(&buf[..len]) }
}

/// G2: a URL `safe_url` keeps never has a scheme, as a browser reads it, other
/// than http, https, mailto or tel. The browser model (WHATWG URL): leading C0
/// controls and spaces stripped, tab and newlines removed anywhere, a scheme
/// is an ASCII letter then letters, digits, `+`, `-`, `.`, up to the first `:`.
#[kani::proof]
#[kani::unwind(8)]
#[kani::solver(cadical)]
fn safe_url_keeps_no_dangerous_scheme() {
    let mut buf = [0; 6];
    let s = any_ascii(&mut buf);
    kani::assume(safe_url(s));
    let (mut scheme, mut len) = ([0u8; 6], 0);
    let start = s.bytes().take_while(|&b| b <= b' ').count();
    for &b in &s.as_bytes()[start..] {
        match b {
            b'\t' | b'\n' | b'\r' => {}
            b':' => {
                let scheme = &scheme[..len];
                let valid = scheme.first().is_some_and(u8::is_ascii_alphabetic)
                    && scheme
                        .iter()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'));
                if valid {
                    assert!(
                        [&b"http"[..], b"https", b"mailto", b"tel"]
                            .iter()
                            .any(|ok| scheme.eq_ignore_ascii_case(ok))
                    );
                }
                return;
            }
            b => {
                scheme[len] = b;
                len += 1;
            }
        }
    }
}
