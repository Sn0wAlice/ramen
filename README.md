<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img alt="ramen" src="assets/logo.svg" width="320">
</picture>

**Security you can't forget to call.**

HTML templates for actix-web, checked by the compiler.

[![crates.io](https://img.shields.io/crates/v/ramen.svg)](https://crates.io/crates/ramen)
[![docs.rs](https://img.shields.io/docsrs/ramen)](https://docs.rs/ramen)
[![license: MIT](https://img.shields.io/badge/license-MIT-2f9e44.svg)](LICENSE)

</div>

You write plain HTML with Rust values in braces. The compiler escapes them,
filters URLs and signs scripts with the CSP nonce: there is no "safe" function
to remember. Components are ready to use, and `ramen add` copies one into your
project when you want to make it your own.

```html
<!-- templates/hello.html -->
<h1>Hello, {name}</h1>
<Button kind="submit">Save</Button>
```

```rust
fn hello(name: String) -> Markup<'static> {
    html_file!("templates/hello.html")
}
```

```bash
cargo run --example demo        # the guestbook demo
cargo install --path cli        # the `ramen` CLI
ramen add button                # copy a component to customise it
```

Every page is also served as Markdown to agents that ask for it, and
`ramen mcp` gives them the component catalogue:

```bash
curl -H "Accept: text/markdown" http://127.0.0.1:8080/
ramen mcp                       # started by the agent, not by you
```

Documentation is in [`docs/`](docs/Home.md): start with
[Getting started](docs/Getting-Started.md) and [Security](docs/Security.md).

Version 0.1: tested, not audited yet. Read [what it does not cover](docs/Security.md)
before relying on it.
