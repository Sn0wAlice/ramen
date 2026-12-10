# Actix integration

Everything here is in `src/actix.rs`, behind the `actix` feature (on by
default).

## Returning templates

`Markup` implements `Responder`. Return it from a handler:

```rust
#[get("/users/{name}")]
async fn user(name: web::Path<String>) -> Markup<'static> {
    let name = name.into_inner();
    html! { <h1>{name}</h1> }
}
```

The response is `200 OK` with `Content-Type: text/html; charset=utf-8`.

To choose between a page and something else (a redirect after a form post),
use actix's `Either`:

```rust
#[post("/")]
async fn save(form: web::Form<Entry>) -> Either<Markup<'static>, HttpResponse> {
    match validate(&form) {
        Err(message) => Either::Left(page(Some(message))),
        Ok(()) => Either::Right(
            HttpResponse::SeeOther().insert_header((header::LOCATION, "/")).finish(),
        ),
    }
}
```

Handlers return `Markup<'static>`: the template owns its data. Move values in
(`{name}`), or clone what you still need afterwards.

## The security middleware

```rust
use actix_web::middleware::from_fn;

App::new()
    .wrap(from_fn(ramen::actix::security))
```

For each request it:

1. Refuses cross-origin state-changing requests with `403`.
2. Generates the nonce and stores a `Ctx` in the request extensions.
3. Calls your handler.
4. Adds the `Content-Security-Policy` (with the nonce) and the other headers.

Details and reasoning for each step are on the [Security](Security) page.

### Configuring it

Register a `Security` value as app data. Without one, `Security::default()` is
used.

```rust
use actix_web::web::Data;
use ramen::actix::Security;

let security = Security {
    // A separate front end may post here; every other origin is still refused.
    allowed_origins: vec!["https://app.example.com".into()],
    ..Security::default()
};

App::new()
    .app_data(Data::new(security))
    .wrap(from_fn(ramen::actix::security))
```

### Without the middleware

Templates still escape values, filter URLs and refuse unsafe markup: those
happen in the macro. What is missing is everything tied to the request: no CSP
header, no other headers, no cross-origin check, and `<script>` tags get an
empty nonce.

## Reading the context yourself

The middleware stores the `Ctx` in the request extensions. You only need it to
render a `Markup` by hand, for example into an email or a cached fragment:

```rust
use actix_web::HttpMessage;

let ctx = req.extensions().get::<ramen::Ctx>().cloned().unwrap_or_default();
let html: String = markup.render(&ctx);
```

## Serving the stylesheet

The default CSP allows stylesheets from your own origin. ramen provides a
handler for the library stylesheet:

```rust
App::new().route("/ramen.css", web::get().to(ramen::actix::css))
```

If you copied components with `ramen add`, serve your local copy instead, so
your edits to `ramen.css` apply:

```rust
#[get("/ramen.css")]
async fn css() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/css; charset=utf-8")
        .body(components::CSS)
}
```
