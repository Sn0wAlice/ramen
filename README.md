# ramen

HTML templating for actix-web where the template compiler does the security
work, with ready-made components you can copy and make your own.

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
curl -H "Accept: text/markdown" http://127.0.0.1:8080/   # any page, as Markdown, for AI agents
ramen mcp                       # MCP server for AI agents (started by the agent)
```

Documentation is in [`docs/`](docs/Home.md): start with
[Getting started](docs/Getting-Started.md) and [Security](docs/Security.md).

Early draft: not published, not audited.
