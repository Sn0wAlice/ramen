# Threat model

What ramen defends, against whom, and which test fails if a defence breaks. It
is the scope for a review or an audit: a way around a guarantee below is a
vulnerability, report it as [SECURITY.md](https://github.com/Sn0wAlice/ramen/blob/main/SECURITY.md) says.

## What is protected

| Asset | Harm if lost |
| --- | --- |
| The visitor's browser session | Script runs as the visitor, reads the page, acts with their cookies (XSS). |
| The visitor's intent | Another site makes their browser change state on yours (CSRF), or frames your page (clickjacking). |
| The AI agent reading the Markdown rendering | Page content injects links, headings or instructions the agent takes as the page's own structure. |
| The developer's project | `ramen add` or the MCP server writes outside the project folder. |

## Trust boundaries

```
 template literals ──trusted──┐
 (your source code)           ├─► html! ─► Markup ─► HTML / Markdown ─► browser / agent
 {values} ─────────untrusted──┘                ▲
                                     middleware: nonce, CSP, headers, CSRF
```

- **Trusted:** everything written in the template itself: tags, literal
  attributes, literal URLs, text between quotes, and `Raw(...)`.
- **Untrusted:** every `{value}`, whatever its type, and every request header.
- The compiler enforces the line: an untrusted value can only land where an
  escaping or checking function sits between it and the output.

## Attackers

| Attacker | Controls | Wants |
| --- | --- | --- |
| A user of your site | Any string your app renders: names, comments, URLs, uploaded image bytes. | Script in another visitor's page, a link that runs code, structure in the Markdown. |
| Another website | What a visitor's browser sends to you: forms, `fetch`, frames. | A state change with the visitor's cookies, or your page in a frame. |
| A network attacker | The connection, if it is not HTTPS. | Downgrade and sniffing. Only HSTS and `nosniff` are in scope here. |
| A compromised dependency | Code that runs at build time (`syn`, `quote`, `rstml`) or at run time. | Anything. Mitigated, not prevented: see below. |

## Guarantees and their checks

| # | Guarantee | Enforced in | Checked by |
| --- | --- | --- | --- |
| G1 | A value in element content or an attribute never adds a tag or an attribute. | `escape` (`src/shared.rs`), always double-quoted attributes | `escaped_text_has_no_markup_and_round_trips`, `values_in_content_and_attributes_cannot_break_out`, `tests/differential.rs`, fuzz `html` |
| G2 | A value in a URL attribute never gives the browser a scheme other than http, https, mailto, tel. | `safe_url` (`src/lib.rs`) | Kani proof `safe_url_keeps_no_dangerous_scheme`, `no_url_a_browser_would_run_gets_through`, `every_url_attribute_is_filtered`, differential, fuzz `html` |
| G3 | A `data:` URL from a value is a base64 PNG, JPEG, GIF or WebP, nothing else. | `DataImage` | `only_base64_raster_images_pass_as_data_images` |
| G4 | JSON from a value cannot close its `<script>` block. | `Json` | `json_cannot_leave_its_script_block`, differential |
| G5 | Markup that escaping cannot protect does not compile: values inside `<script>` / `<style>`, `on*` handlers, `style`, `srcdoc`, `http-equiv` and SVG animation values from `{values}`, hand-written nonces. | `html!` (compile time) | `compile_fail` doctests in `src/lib.rs` |
| G6 | Every `<script>` and `<style>` carries the request's nonce; nonces never repeat. | `html!` + middleware | `scripts_and_styles_always_carry_the_request_nonce`, `every_response_is_secured_and_nonces_never_repeat` |
| G7 | Every response, error pages included, has the CSP and the security headers. | `ramen::actix::security` | `errors_from_inner_middleware_get_the_headers`, `the_configuration_is_honoured` |
| G8 | A cross-origin, state-changing browser request is refused unless its origin is listed. | `ramen::actix::security` | `sec_fetch_site_decides_for_unsafe_methods`, `origin_fallback_*`, `allowed_origins_*` |
| G9 | A value adds no structure to the Markdown rendering. | `md_escape`, `md::attr`, `md::text` | `markdown_escaping_is_inert_and_reversible`, `values_cannot_add_structure_to_the_markdown_rendering`, fuzz `markdown` |
| G10 | `ramen add` and the MCP server write only inside the project. | `cli/src` | `add_component_stays_inside_the_project` |

The Kani proof covers every ASCII URL up to 6 bytes (see
[Security](Security#how-it-is-tested)): `data:x` fits, `javascript:` does not, and
is left to the property tests and the fuzzers, like everything else: strong
evidence, not proof.

## Supply chain

- Dependencies are checked on every push by `cargo deny`: RustSec advisories,
  yanked versions, licences, and crates.io as the only source.
- The runtime has two dependencies, both optional: `actix-web` and `getrandom`.
  The macro has three: `syn`, `quote`, `rstml`.
- Crates are published from CI with crates.io Trusted Publishing, no stored
  token. CLI binaries carry a build provenance attestation.

## Out of scope

- HTML passed through `Raw(...)`, and protections you turned off (`csrf: false`,
  a relaxed `csp`).
- State changes behind `GET` routes.
- Authentication, sessions, authorisation, rate limiting, input validation.
- What the browser or the agent does with correct output: browser bugs, an
  agent that follows instructions written in plain page text. ramen keeps a
  value from becoming structure; it does not judge what the text says.
- Denial of service through very large values.
