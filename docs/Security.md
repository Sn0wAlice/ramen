# Security

ramen's position: the safe output should be what you get by writing the
obvious template. Protections are applied by the template compiler and one
middleware, not by functions you have to remember to call.

## Overview

| Protection | Stops | Where | When |
| --- | --- | --- | --- |
| [Escaping](#escaping) | HTML injection (XSS) through values | `html!` | Always |
| [URL allowlist](#url-allowlist) | `javascript:` and `data:` links | `html!` | Always |
| [CSP nonce](#csp-nonce) | Injected or third-party scripts running | `html!` + middleware | With the middleware |
| [Compile-time refusals](#compile-time-refusals) | Markup that defeats the CSP | `html!` | Always |
| [Cross-origin request check](#cross-origin-requests-csrf) | CSRF | middleware | With the middleware |
| [Response headers](#response-headers) | Sniffing, clickjacking, downgrade | middleware | With the middleware |

"With the middleware" means after
`.wrap(from_fn(ramen::actix::security))`. See [Actix integration](Actix).

## Escaping

Every `{value}` is escaped for HTML before it is written, in element content
and in attributes. The characters `&`, `<`, `>`, `"` and `'` become entities.

```rust
let name = "<script>alert(1)</script>";
html! { <p title={name}>{name}</p> }
// <p title="&lt;script&gt;...">&lt;script&gt;alert(1)&lt;/script&gt;</p>
```

There is no flag to turn it off for a template. The only way to write
unescaped HTML is the explicit `Raw(...)` wrapper, which is easy to search for
in a code review.

Attribute values are always written inside double quotes, so a value cannot
close the attribute and start a new one.

## URL allowlist

Escaping is not enough for links: `javascript:alert(1)` contains nothing to
escape, yet runs code when clicked. So dynamic values in URL attributes pass an
allowlist.

| | |
| --- | --- |
| Attributes | `href`, `xlink:href`, `src`, `action`, `formaction`, `poster`, `cite`, `data`, `ping` |
| Allowed | Relative URLs (`/path`, `?q=1`, `#top`, `page.html`), and the schemes `http`, `https`, `mailto`, `tel` |
| Refused | Everything else: `javascript:`, `data:`, `vbscript:`, `file:`, ... |

A refused URL is replaced by `#`. The check is an allowlist, so obfuscations
such as mixed case, leading spaces or a tab inside the scheme are refused too:
they are not one of the four known schemes.

```rust
let link = "javascript:alert(document.cookie)";
html! { <a href={link}>"site"</a> }      // <a href="#">site</a>
```

Literal URLs you type in the template (`href="..."`) are trusted and not
checked.

The one way to pass a `data:` URL is `DataImage`: base64 PNG, JPEG, GIF or
WebP only, which a browser displays and never runs. SVG is refused, since an
SVG image can carry scripts. See [Templates](Templates#images-as-data-urls).

## CSP nonce

A Content Security Policy tells the browser which scripts may run. ramen uses a
nonce: a random value created for each request.

1. The middleware generates 128 random bits from the operating system.
2. The macro writes `nonce="..."` on every `<script>` and `<style>` in your
   templates.
3. The middleware sends the header
   `Content-Security-Policy: script-src 'self' 'nonce-...'` with the same value.

The browser runs a script only if it carries that nonce or is loaded from your
own origin. A `<script>` that an attacker manages to inject has no nonce and
cannot guess one, so it does not run. This is a second line of defence behind
escaping.

You never write or read the nonce. It lives in the request's
[`Ctx`](Architecture).

## Compile-time refusals

Some markup would work against the policy. The macro rejects it with a compile
error:

| Markup | Reason |
| --- | --- |
| `onclick="..."`, `onerror=...`, any `on*` attribute | Inline handlers are blocked by the CSP, and are the classic injection target. Use `addEventListener` in a script. |
| A `nonce` attribute written by hand | A fixed nonce is a guessable nonce. |
| A `<script>` or `<style>` body containing its own closing tag | It would end the element early and let the rest be parsed as HTML. |
| `srcdoc={value}` | The browser decodes the entities, then parses the value as a whole HTML document: escaping does not protect it. Use `src`. |
| `style={value}` | CSS has no escaping in ramen, and the default CSP blocks inline styles anyway. Use a class. |
| `http-equiv={value}`, or `content={value}` on a `<meta http-equiv>` | A `refresh` would redirect to a URL that skips the allowlist. `content={value}` on other `<meta>` tags (a description) is fine. |
| `to`, `from`, `values`, `by` with a value on SVG `<set>` / `<animate>` | An animation can rewrite a link's `href` to `javascript:`. |

These refusals only concern `{values}`: the same attributes written as literals
are yours, and trusted.

`<script>` and `<style>` bodies are static strings. They cannot contain
`{values}`: mixing data into code is how script injection happens. Pass data
through a `data-` attribute instead (see [Templates](Templates#scripts-and-styles)).

## Cross-origin requests (CSRF)

A CSRF attack makes a visitor's browser send a request to your site from
another site, using the visitor's cookies.

ramen does not use tokens. Browsers already state where a request comes from,
and the middleware reads that:

| Request | Decision |
| --- | --- |
| `GET`, `HEAD`, `OPTIONS`, `TRACE` | Allowed. These must not change state. |
| `Origin` listed in `allowed_origins` | Allowed. |
| `Sec-Fetch-Site: same-origin` or `none` | Allowed. |
| `Sec-Fetch-Site` with any other value (`same-site`, `cross-site`, ...) | Refused with `403`. |
| No `Sec-Fetch-Site`, `Origin` equal to the request's origin | Allowed. |
| No `Sec-Fetch-Site`, any other `Origin` (including `null`) | Refused with `403`. |
| Neither header | Allowed: not a browser (curl, an API client), so no cookies to abuse. |

The request's origin is its scheme, host and port, compared without regard to
case: `http://example.com` posting to `https://example.com` is refused, like
`http://example.com:8080`.

Consequences worth knowing:

- Forms need nothing: no hidden field, no extractor.
- A state change behind a `GET` route is not protected. Use `POST`.
- A legitimate cross-origin `POST` from a browser (a separate front-end
  origin, a partner site) is refused. List that origin in `allowed_origins`
  (`"https://app.example.com"`: scheme, host and port must match), rather than
  turning the whole check off with `csrf: false`.
- Behind a reverse proxy, the scheme and host are taken from actix's connection
  info, which honours `Forwarded` and `X-Forwarded-*` headers. Make sure your
  proxy sets them: a TLS proxy that does not send `X-Forwarded-Proto: https`
  makes same-origin requests from older browsers (no `Sec-Fetch-Site`) look
  cross-origin. A visitor's browser cannot forge these headers in a cross-site
  form post, so trusting them does not open a CSRF hole.

## Response headers

Set on every response by the middleware, error pages included (the `403` of the
cross-origin check, and errors from middleware wrapped inside it):

| Header | Default value | Effect |
| --- | --- | --- |
| `Content-Security-Policy` | see below | Restricts what the page may load and run. |
| `X-Content-Type-Options` | `nosniff` | The browser does not guess content types. |
| `Referrer-Policy` | `strict-origin-when-cross-origin` | Other sites see your origin, not the full URL. |
| `Cross-Origin-Opener-Policy` | `same-origin` | Pages you open or that open you cannot script your window. |
| `Strict-Transport-Security` | `max-age=63072000; includeSubDomains` | HTTPS only for two years. Ignored by browsers over plain HTTP, so harmless in development. |

The default policy:

```
default-src 'self';
script-src 'self' 'nonce-{nonce}' 'strict-dynamic';
style-src 'self' 'nonce-{nonce}';
object-src 'none';
base-uri 'self';
form-action 'self';
frame-ancestors 'none';
require-trusted-types-for 'script'
```

| Directive | Meaning |
| --- | --- |
| `default-src 'self'` | Images, fonts, fetches: your origin only. |
| `script-src` | Only `<script>` tags carrying the nonce, and the scripts they load. `'strict-dynamic'` makes current browsers ignore `'self'`, so a script file someone manages to put on your origin (an upload, a JSONP route) still cannot run; older browsers fall back to `'self'`. ramen puts the nonce on every `<script>` it renders, `src` included. |
| `style-src` | Your origin, plus inline `<style>` tags carrying the nonce. |
| `object-src 'none'` | No plugins. |
| `base-uri 'self'` | An injected `<base>` cannot redirect your relative URLs. |
| `form-action 'self'` | Forms post only to your origin. |
| `frame-ancestors 'none'` | Nobody can put your pages in a frame (clickjacking). |
| `require-trusted-types-for 'script'` | [Trusted Types](https://developer.mozilla.org/docs/Web/API/Trusted_Types_API): your JavaScript cannot pass a plain string to `innerHTML`, `insertAdjacentHTML`, `eval` and the other DOM sinks; the browser throws instead (DOM XSS). Use `textContent`, or define a policy. Supported by Chromium-based browsers; others ignore it. |

Two things the stricter policy refuses that a looser one would accept: a script
tag written in a static `.html` file or through `Raw(...)` without the nonce,
and JavaScript that builds HTML from strings. To allow them, remove
`'strict-dynamic'` or `require-trusted-types-for 'script'` from `csp`.

### Violation reports

Set `report_to` to a URL and browsers send a report there each time the policy
blocks something, which shows both attacks and the policy breaking your own
pages:

```rust
let security = Security {
    report_to: Some("https://reports.example.com/csp".into()),
    ..Default::default()
};
```

The middleware adds `report-to csp; report-uri <url>` to the policy (Firefox
only knows `report-uri`) and the `Reporting-Endpoints` header. ramen does not
collect the reports: point it at a report collector service, or at a route of
your own. That route receives cross-origin `POST`s from browsers, so mount it
outside the middleware's scope, or the CSRF check may refuse them.

## Configuration

Everything above is one struct, with the strict values as `Default`:

```rust
use actix_web::web::Data;
use ramen::actix::Security;

let mut security = Security::default();
security.csp = security.csp.replace("default-src 'self'", "default-src 'self'; img-src 'self' https://images.example.com");

App::new()
    .app_data(Data::new(security))
    .wrap(from_fn(ramen::actix::security))
```

| Field | Type | Role |
| --- | --- | --- |
| `csp` | `String` | The policy. `{nonce}` is replaced per request. |
| `csrf` | `bool` | The cross-origin request check. |
| `allowed_origins` | `Vec<String>` | Origins whose cross-origin requests are accepted, as `"https://host:port"`. Empty by default. |
| `markdown` | `bool` | Serve the [Markdown rendering](Markdown) to clients that ask for `text/markdown`. On by default. |
| `report_to` | `Option<String>` | Where browsers send [CSP violation reports](#violation-reports). `None` by default. |
| `headers` | `Vec<(HeaderName, HeaderValue)>` | The other headers. Add, change or remove entries. |

## How it is tested

Each guarantee above has a test that fails if it breaks. CI runs them on every
push and pull request.

| Test | What it checks |
| --- | --- |
| `compile_fail` doctests (`src/lib.rs`) | Each refused construction stays refused. |
| Property tests (`src/props.rs`) | Tens of thousands of hostile values: escaping, the URL allowlist against a browser's reading of the scheme, Markdown escaping, the nonce. |
| Differential tests (`tests/differential.rs`) | The rendered HTML is read back by a WHATWG tokenizer (html5gum): a value never adds a tag or an attribute, and no runnable link survives. |
| Middleware tests (`src/actix.rs`) | The CSRF decision table and the headers, error pages included. |
| Fuzzing (`fuzz/`) | Two cargo-fuzz targets, `html` and `markdown`, run 10 minutes each every night from versioned seeds. |
| Kani proof (`src/verify.rs`) | For *every* ASCII URL up to 6 bytes, not a sample: a URL the allowlist keeps has no scheme a browser would run. Weekly. |

To fuzz locally (nightly Rust and `cargo install cargo-fuzz`):

```sh
cd fuzz
cargo +nightly fuzz run html seeds/html
```

To run the proof (`cargo install --locked kani-verifier && cargo kani setup`):

```sh
cargo kani --lib --no-default-features
```

What each guarantee protects, against whom, and which test checks it:
[Threat model](Threat-Model).

## What ramen does not do

Being clear about limits is part of a security feature.

- **It does not sanitise HTML.** `Raw(user_html)` writes what you give it. To
  accept rich text from users, sanitise it first with a dedicated library.
- **Inline `style="..."` attributes are blocked by the default CSP.** Use
  classes, or relax `style-src` knowingly.
- **CSS and JavaScript contexts have no escaping**, which is why values are not
  allowed there at all.
- **Authentication, sessions, rate limiting and input validation** are outside
  the scope of a template library.
- The library is a young draft and **has not been audited**.
