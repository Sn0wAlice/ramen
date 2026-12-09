# Getting started

## Run the demo

The repository ships a small guestbook that uses everything: templates,
components, the security middleware.

```bash
cargo run --example demo
```

Open http://127.0.0.1:8080. The guestbook is seeded with hostile entries (a
script tag as a name, a `javascript:` link, an `onerror` payload). They are
stored as-is and rendered harmless; the [Security](Security) page explains why.

The source is `examples/demo/main.rs` and three HTML files in
`examples/demo/templates/`.

## Use it in a project

ramen is not published on crates.io yet. Depend on it by path or git:

```toml
[dependencies]
ramen = { path = "../ramen" }
actix-web = "4"
```

A minimal app:

```rust
use actix_web::{App, HttpServer, get, middleware::from_fn};
use ramen::{Markup, html};

#[get("/")]
async fn index() -> Markup<'static> {
    let visitor = "<b>you</b>";
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <body>
                <h1>"Hello, " {visitor}</h1>
            </body>
        </html>
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    HttpServer::new(|| {
        App::new()
            .wrap(from_fn(ramen::actix::security))
            .service(index)
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}
```

For anything bigger than this, put the HTML in a file and load it with
`html_file!("templates/index.html")`: see [Templates](Templates#html-files).

Two things to notice:

- The handler returns `Markup`. ramen renders it and sets the content type.
- `.wrap(from_fn(ramen::actix::security))` turns the security layer on with
  strict defaults. Without it templates still escape values, but no CSP is sent
  and scripts get an empty nonce. See [Actix integration](Actix).

## Add components

Components are in the library. Import them and serve the stylesheet:

```rust
use ramen::ui::{Button, Card};

App::new()
    .wrap(from_fn(ramen::actix::security))
    .route("/ramen.css", web::get().to(ramen::actix::css))
```

```html
<link rel="stylesheet" href="/ramen.css">
```

To change a component, copy it into your project and edit your copy:

```bash
cargo install --path cli     # once, from a checkout of ramen
ramen add button             # in your project
```

See [Components](Components) for the model and the catalogue, and [CLI](CLI)
for what `ramen add` writes.

## Render without a server

`Markup` does not need actix. This is how the tests work:

```rust
use ramen::{Ctx, html};

let page = html! { <p>"Hi"</p> };
let out = page.render(&Ctx { nonce: "test".into() });
assert_eq!(out, "<p>Hi</p>");
```

To build ramen without actix, disable the default feature:
`ramen = { path = "...", default-features = false }`. The features are `actix`
(middleware and responder) and `ui` (the components); both are on by default.
