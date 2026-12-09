//! A guestbook: the smallest app that exercises templates, components and the
//! security layer together.
//!
//! cargo run --example demo   ->   http://127.0.0.1:8080

use std::sync::Mutex;

use actix_web::{
    App, Either, HttpResponse, HttpServer, get, http::header, middleware::from_fn, post, web,
};
use ramen::{Markup, html, html_file};
use serde::Deserialize;

use ramen::ui::{self, Alert, Badge, Button, Card, Dialog, Field, Input, badge};

// `default`: a client that is not a browser may leave optional fields out.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Entry {
    name: String,
    website: String,
    message: String,
}

type Entries = web::Data<Mutex<Vec<Entry>>>;

/// Entries a hostile visitor would post. They are stored as-is and rendered harmless.
fn seed() -> Vec<Entry> {
    let e = |name: &str, website: &str, message: &str| Entry {
        name: name.into(),
        website: website.into(),
        message: message.into(),
    };
    vec![
        e("Ada", "https://example.com", "First! Nice guestbook."),
        e(
            "<script>alert('xss')</script>",
            "",
            "My name is a script tag.",
        ),
        e(
            "Mallory",
            "javascript:alert(document.cookie)",
            "Click my website link.",
        ),
        e("Eve", "", r#""><img src=x onerror=alert(1)>"#),
    ]
}

// Templates are plain HTML files. `{...}` inside them is Rust, resolved here:
// each function's arguments and locals are the template's variables.

fn layout(title: &'static str, body: Markup<'static>) -> Markup<'static> {
    html_file!("examples/demo/templates/layout.html")
}

fn entry(e: Entry) -> Markup<'static> {
    let has_site = !e.website.is_empty();
    // Small pieces can stay inline. A dynamic href goes through the URL allowlist.
    let site = has_site
        .then(|| html! { <a class="muted" href={e.website} rel="nofollow noopener">"website"</a> });
    html_file!("examples/demo/templates/entry.html")
}

fn page(entries: Vec<Entry>, draft: Entry, error: Option<&'static str>) -> Markup<'static> {
    let count = entries.len();
    let list: Vec<_> = entries.into_iter().rev().map(entry).collect();
    let alert = error.map(|msg| {
        html! { <Alert variant={ui::alert::Variant::Destructive} title="Not saved">{msg}</Alert> }
    });
    let name_error = if draft.name.trim().is_empty() && error.is_some() {
        "Required."
    } else {
        ""
    };

    layout(
        "ramen guestbook",
        html_file!("examples/demo/templates/page.html"),
    )
}

#[get("/")]
async fn index(entries: Entries) -> Markup<'static> {
    page(entries.lock().unwrap().clone(), Entry::default(), None)
}

#[post("/")]
async fn sign(entries: Entries, form: web::Form<Entry>) -> Either<Markup<'static>, HttpResponse> {
    let draft = form.into_inner();
    let mut entries = entries.lock().unwrap();
    if draft.name.trim().is_empty() || draft.message.trim().is_empty() {
        return Either::Left(page(
            entries.clone(),
            draft,
            Some("Name and message are required."),
        ));
    }
    if draft.message.chars().count() > 280 {
        return Either::Left(page(
            entries.clone(),
            draft,
            Some("Message is over 280 characters."),
        ));
    }
    entries.push(draft);
    Either::Right(
        HttpResponse::SeeOther()
            .insert_header((header::LOCATION, "/"))
            .finish(),
    )
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let entries: Entries = web::Data::new(Mutex::new(seed()));
    println!("guestbook on http://127.0.0.1:8080");
    HttpServer::new(move || {
        App::new()
            .app_data(entries.clone())
            .wrap(from_fn(ramen::actix::security))
            .service(index)
            .service(sign)
            .route("/ramen.css", web::get().to(ramen::actix::css))
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}
