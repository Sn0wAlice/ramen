<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img alt="ramen" src="assets/logo.svg" width="320">
</picture>

### Security you can't forget to call.

HTML templates for actix-web. You write plain HTML;<br>
the compiler escapes it, filters it and signs it.

[![license: MIT](https://img.shields.io/badge/license-MIT-2f9e44.svg)](LICENSE)
[![rust: 2024 edition](https://img.shields.io/badge/rust-2024_edition-14211b.svg)](Cargo.toml)
[![actix-web 4](https://img.shields.io/badge/actix--web-4-f2a01b.svg)](docs/Actix.md)
[![status: 0.2, not audited](https://img.shields.io/badge/status-0.2%2C_not_audited-d93d72.svg)](docs/Security.md#what-ramen-does-not-do)

[Getting started](docs/Getting-Started.md) ·
[Security](docs/Security.md) ·
[Components](docs/Components.md) ·
[AI agents](docs/Markdown.md) ·
[Roadmap](docs/Roadmap.md)

</div>

---

Most template engines give you a "safe" function and trust you to call it
every time. ramen moves the rule into the compiler: the `html!` macro sees
every tag and every attribute of your template, so it escapes values, filters
URLs, puts the CSP nonce on scripts and refuses dangerous markup **before your
code runs**. There is no flag to turn it off.

The safe page is the one you get by writing the obvious template.

```html
<!-- templates/hello.html -->
<h1>Hello, {name}</h1>
<a href={website}>Website</a>
<Button kind="submit">Save</Button>
```

```rust
fn hello(name: String, website: String) -> Markup<'static> {
    html_file!("templates/hello.html")
}
```

## What the compiler does for you

Feed it hostile input and see what comes out.

```rust
let name    = "<script>alert(1)</script>";
let website = "javascript:alert(document.cookie)";

html! { <p title={name}>{name}</p> <a href={website}>"site"</a> }
```

```html
<p title="&lt;script&gt;alert(1)&lt;/script&gt;">&lt;script&gt;alert(1)&lt;/script&gt;</p><a href="#">site</a>
```

Markup that would defeat the Content Security Policy does not compile at all:

```rust
html! { <button onclick="steal()">"Pay"</button> }
```

```text
error: inline event handlers are blocked by the CSP: use a <script> and addEventListener
 --> src/main.rs:2:21
  |
2 |     html! { <button onclick="steal()">"Pay"</button> }
  |                     ^^^^^^^
```

| You write | ramen does | It stops |
| --- | --- | --- |
| `{value}` anywhere | HTML-escapes `& < > " '` | XSS through values |
| `href={url}`, `src={url}`, … | Lets only relative URLs and `http`, `https`, `mailto`, `tel` through, `#` otherwise | `javascript:` and `data:` links |
| `<script>`, `<style>` | Adds the per-request nonce, matched by the CSP header | Injected scripts running |
| `onclick=`, a hand-written `nonce` | Compile error | Inline handlers, guessable nonces |
| `srcdoc={…}`, `style={…}`, a dynamic `<meta>` refresh, SVG animation values | Compile error | The places where escaping is not enough |
| `el.innerHTML = text` in your JavaScript | The browser throws (Trusted Types in the default CSP) | DOM XSS |
| A cross-site `POST` | `403`, from `Sec-Fetch-Site` and `Origin`, no tokens | CSRF |
| Any response | CSP, `nosniff`, `Referrer-Policy`, `COOP`, HSTS | Sniffing, clickjacking, downgrade |

The full reasoning, the default policy and **what ramen does not cover** are
in [Security](docs/Security.md). Read that last part before relying on it.

## Quick start

ramen is not on crates.io yet. Depend on it from git:

```toml
[dependencies]
ramen = { git = "https://github.com/Sn0wAlice/ramen" }
actix-web = "4"
```

```rust
use actix_web::{App, HttpServer, get, middleware::from_fn};
use ramen::{Markup, html};

#[get("/")]
async fn index() -> Markup<'static> {
    let visitor = "<b>you</b>";
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <body><h1>"Hello, " {visitor}</h1></body>
        </html>
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    HttpServer::new(|| {
        App::new()
            .wrap(from_fn(ramen::actix::security)) // CSP, nonce, CSRF, headers
            .service(index)
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}
```

Or run the guestbook demo, seeded with hostile entries that render harmless:

```bash
cargo run --example demo        # http://127.0.0.1:8080
```

## What's in the bowl

| | |
| --- | --- |
| **Templates are HTML, compiled** | `.html` files with `html_file!`, or inline with `html!`. Rust values in braces, components as capitalised tags. Checked with your code, nothing loaded at runtime. → [Templates](docs/Templates.md) |
| **Security in the code generator** | Escaping, URL allowlist, CSP nonce, compile-time refusals, plus one middleware for headers and CSRF. Strict by default, one `Security` struct to adjust. → [Security](docs/Security.md) |
| **Components, yours to change** | Use them from `ramen::ui` as they are. When one does not fit, `ramen add` copies its file into your project and your copy takes over. → [Components](docs/Components.md) |
| **Pages AI agents can read** | Every page is also served as Markdown to clients that send `Accept: text/markdown`: same handler, same template. Forms read as actions. → [Markdown](docs/Markdown.md) |
| **An MCP server for coding agents** | `ramen mcp` lets an agent find components, read their docs and the template rules, and add them to the project. → [MCP](docs/MCP.md) |

## Components

Alert · Badge · Button · Card · Dialog · Field · Input

```rust
use ramen::ui::{Button, Card};
```

```bash
cargo install --path cli        # once, from a checkout (or a release binary: docs/CLI.md)
ramen add button                # button.rs is now yours to edit
```

No theme object, no override system: to change a button, edit your
`button.rs`. Every component works under the strict CSP and renders to
Markdown.

## For AI agents

```bash
curl -H "Accept: text/markdown" http://127.0.0.1:8080/
```

On the demo guestbook that is about 4000 bytes of HTML against 800 bytes of
Markdown, with no HTML parsed at runtime: the macro emits both renderings at
compile time.

For coding agents, register the MCP server at the root of your project:

```json
{ "mcpServers": { "ramen": { "command": "ramen", "args": ["mcp"] } } }
```

## How it works

```text
page.html ─► html_file! ─► html! ─► Markup ─► security middleware ─► response
             (reads it)    (escapes,  (a closure,  (nonce, CSP, CSRF,
                           refuses,    rendered     headers)
                           compiles)   per request)
```

Static HTML is escaped at compile time and merged into as few string literals
as possible. Dynamic values go through two traits, `Render` and `AttrValue`:
a type that implements neither cannot be put in a template, which is a compile
error rather than a runtime surprise. → [Architecture](docs/Architecture.md)

## Status

Version 0.2: tested, not published, **not audited yet**. The
[roadmap](docs/Roadmap.md) lists what is planned: `if` / `for` in templates,
streaming rendering, a remote component registry, an axum
layer.

Found a way around one of the protections? Please report it privately, as
[SECURITY.md](SECURITY.md) explains.

## Documentation

| Start | Concepts | Agents | Security |
| --- | --- | --- | --- |
| [Home](docs/Home.md) | [Architecture](docs/Architecture.md) | [Markdown rendering](docs/Markdown.md) | [Security](docs/Security.md) |
| [Getting started](docs/Getting-Started.md) | [Templates](docs/Templates.md) | [MCP server](docs/MCP.md) | [Actix integration](docs/Actix.md) |
| [Roadmap](docs/Roadmap.md) | [Components](docs/Components.md) · [CLI](docs/CLI.md) | [Agent guide](docs/Agent-Guide.md) | |

## License

[MIT](LICENSE)
