<p align="center"><img alt="ramen" src="https://raw.githubusercontent.com/Sn0wAlice/ramen/main/assets/logo.svg" width="280"></p>

<p align="center"><b>Security you can't forget to call.</b></p>

ramen is HTML templating for actix-web where the safe page is the one you get
by writing the obvious template. Three ideas:

1. **Templates are HTML, compiled.** You write ordinary `.html` files, or
   inline HTML with the `html!` macro, with Rust values in braces. They are
   checked and compiled with your code: no template language to learn, no file
   loaded at runtime.
2. **The compiler does the security work.** The macro sees every tag and
   attribute, so it escapes values, filters URLs, puts the CSP nonce on scripts
   and refuses dangerous markup. There is no "safe" function to remember and no
   flag to turn it off. A middleware sets the matching HTTP headers.
3. **Components are ready, and yours to change.** `ramen::ui` ships components
   you can use straight away. When one does not fit, `ramen add` copies its
   file into your project and your copy replaces the library version.

Every page is also served as Markdown to AI agents that ask for it, and
`ramen mcp` lets them find and add components.

```html
<!-- templates/hello.html -->
<h1>Hello, {name}</h1>
<Button kind="submit">Save</Button>
<script>console.log('runs: it carries the request nonce')</script>
```

```rust
use ramen::{Markup, html_file};

async fn hello(name: String) -> Markup<'static> {
    html_file!("templates/hello.html")
}
```

---

## Pages

| Page | What it covers |
| --- | --- |
| [Getting started](Getting-Started) | Install, first page, run the demo. |
| [Architecture](Architecture) | The crates, and what happens from `html!` to the HTTP response. |
| [Templates](Templates) | HTML files and inline templates: values, attributes, lists, raw HTML. |
| [Components](Components) | The component model, how to write one, and the catalogue (one page per component). |
| [CLI](CLI) | `ramen add` and `ramen list`: copy components into a project. |
| [Markdown for AI agents](Markdown) | Every page is also served as Markdown to clients that ask for it. |
| [MCP server](MCP) | `ramen mcp`: lets an AI agent find, read about and add components. |
| [Agent guide](Agent-Guide) | ramen in one page, for AI agents and people in a hurry. |
| [Security](Security) | Every protection, what it stops, how to configure it, and what it does not cover. |
| [Actix integration](Actix) | The middleware, the `Security` config and returning `Markup` from handlers. |
| [Roadmap](Roadmap) | What is not built yet. |

## Status

Version 0.2. The template macros, the security layer, seven components, the
`ramen add` CLI and the MCP server work and are tested. Nothing is audited
yet: [Security](Security) says what each protection does not cover, and the
[roadmap](Roadmap) lists what is missing.

## About this folder

`docs/` is the source of truth for the documentation. It follows the GitHub
wiki layout (flat folder, `Home.md`, `_Sidebar.md`, links without `.md`) so it
can be mirrored to the wiki later without changes.
