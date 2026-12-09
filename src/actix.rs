//! actix-web integration: `Markup` as a response, and the security middleware.
//!
//! ```ignore
//! App::new()
//!     .app_data(web::Data::new(Security::default())) // optional: this is the default
//!     .wrap(from_fn(ramen::actix::security))
//! ```

use std::sync::LazyLock;

use actix_web::{
    Error, HttpMessage, HttpRequest, HttpResponse, Responder,
    body::MessageBody,
    dev::{ServiceRequest, ServiceResponse},
    error::{ErrorForbidden, ErrorInternalServerError},
    http::header::{self, HeaderName, HeaderValue},
    middleware::Next,
    web::Data,
};

use crate::{Ctx, Markup};

/// Security policy. `Default` is strict; loosen it field by field.
#[derive(Clone)]
pub struct Security {
    /// Content-Security-Policy; `{nonce}` is replaced by the request nonce.
    pub csp: String,
    /// Refuse cross-origin POST/PUT/PATCH/DELETE coming from a browser.
    pub csrf: bool,
    /// Extra headers set on every response.
    pub headers: Vec<(HeaderName, HeaderValue)>,
    /// Answer `Accept: text/markdown` with the Markdown rendering of the page.
    pub markdown: bool,
}

impl Default for Security {
    fn default() -> Self {
        let h = |n, v| (HeaderName::from_static(n), HeaderValue::from_static(v));
        Self {
            csp: "default-src 'self'; script-src 'self' 'nonce-{nonce}'; \
                  style-src 'self' 'nonce-{nonce}'; object-src 'none'; base-uri 'self'; \
                  form-action 'self'; frame-ancestors 'none'"
                .into(),
            csrf: true,
            markdown: true,
            headers: vec![
                h("x-content-type-options", "nosniff"),
                h("referrer-policy", "strict-origin-when-cross-origin"),
                h("cross-origin-opener-policy", "same-origin"),
                // Ignored by browsers over plain HTTP, so safe in dev.
                h(
                    "strict-transport-security",
                    "max-age=63072000; includeSubDomains",
                ),
            ],
        }
    }
}

static DEFAULT: LazyLock<Security> = LazyLock::new(Security::default);

/// CSRF without tokens: browsers say where a request comes from (`Sec-Fetch-Site`,
/// falling back to `Origin`). Requests with neither header are not from a browser.
fn is_cross_origin(req: &ServiceRequest) -> bool {
    if req.method().is_safe() {
        return false;
    }
    let header = |name| {
        req.headers()
            .get(name)
            .and_then(|v: &HeaderValue| v.to_str().ok())
    };
    match (header("sec-fetch-site"), header("origin")) {
        (Some(site), _) => !matches!(site, "same-origin" | "none"),
        (None, Some(origin)) => {
            origin.split_once("://").map(|(_, host)| host) != Some(req.connection_info().host())
        }
        (None, None) => false,
    }
}

/// Middleware: use with `actix_web::middleware::from_fn`.
pub async fn security(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let data = req.app_data::<Data<Security>>().cloned();
    let cfg = data.as_ref().map_or(&*DEFAULT, |d| d.get_ref());

    if cfg.csrf && is_cross_origin(&req) {
        return Err(ErrorForbidden("cross-origin request refused"));
    }

    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(ErrorInternalServerError)?;
    let nonce = format!("{:032x}", u128::from_ne_bytes(bytes));
    req.extensions_mut().insert(Ctx {
        nonce: nonce.clone(),
        markdown: false,
    });

    let mut res = next.call(req).await?;
    let csp = HeaderValue::from_str(&cfg.csp.replace("{nonce}", &nonce))
        .map_err(ErrorInternalServerError)?;
    let headers = res.headers_mut();
    headers.insert(header::CONTENT_SECURITY_POLICY, csp);
    for (name, value) in &cfg.headers {
        headers.insert(name.clone(), value.clone());
    }
    Ok(res)
}

/// Serves the component stylesheet: `.route("/ramen.css", web::get().to(ramen::actix::css))`.
#[cfg(feature = "ui")]
pub async fn css() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/css; charset=utf-8")
        .body(crate::ui::CSS)
}

/// True when the client lists `text/markdown` in `Accept` (and not with `q=0`).
/// Browsers never do; AI agents and `curl -H "Accept: text/markdown"` do.
// ponytail: no q-value ranking against text/html. Add it if a client ever sends both.
fn wants_markdown(req: &HttpRequest) -> bool {
    let accept = req
        .headers()
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok());
    accept.unwrap_or_default().split(',').any(|range| {
        let mut parts = range.split(';').map(str::trim);
        parts
            .next()
            .is_some_and(|t| t.eq_ignore_ascii_case("text/markdown"))
            && !parts.any(|p| matches!(p.strip_prefix("q="), Some(q) if q.parse() == Ok(0.0)))
    })
}

impl Responder for Markup<'_> {
    type Body = String;

    fn respond_to(self, req: &HttpRequest) -> HttpResponse<String> {
        // Without the middleware the nonce is empty: scripts stay inert rather than unprotected.
        let mut ctx = req.extensions().get::<Ctx>().cloned().unwrap_or_default();
        let allowed = req.app_data::<Data<Security>>().is_none_or(|s| s.markdown);
        ctx.markdown = allowed && wants_markdown(req);
        let content_type = if ctx.markdown {
            "text/markdown; charset=utf-8"
        } else {
            "text/html; charset=utf-8"
        };
        HttpResponse::Ok()
            .content_type(content_type)
            // Same URL, two representations: caches must key on Accept.
            .insert_header((header::VARY, "Accept"))
            .message_body(self.render(&ctx))
            .expect("a String body cannot fail")
    }
}

#[cfg(test)]
mod tests {
    use actix_web::{App, http::StatusCode, middleware::from_fn, test, web};

    use super::*;
    use crate::html;

    async fn page() -> Markup<'static> {
        html! { <script>"console.log(1)"</script> }
    }

    #[actix_web::test]
    async fn nonce_matches_csp_and_cross_origin_posts_are_refused() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(security))
                .route("/", web::get().to(page))
                .route("/", web::post().to(page)),
        )
        .await;

        let res = test::call_service(&app, test::TestRequest::get().uri("/").to_request()).await;
        let csp = res
            .headers()
            .get(header::CONTENT_SECURITY_POLICY)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            res.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        let body = String::from_utf8(test::read_body(res).await.to_vec()).unwrap();
        let nonce = body.split('"').nth(1).unwrap();
        assert_eq!(nonce.len(), 32, "{body}");
        assert!(csp.contains(&format!("'nonce-{nonce}'")), "{csp} / {body}");

        let post = |site: Option<&'static str>| {
            let mut req = test::TestRequest::post().uri("/");
            if let Some(site) = site {
                req = req.insert_header(("sec-fetch-site", site));
            }
            test::try_call_service(&app, req.to_request())
        };
        assert_eq!(
            post(Some("same-origin")).await.unwrap().status(),
            StatusCode::OK
        );
        assert_eq!(post(None).await.unwrap().status(), StatusCode::OK); // curl, API client
        let refused = post(Some("cross-site")).await.err().unwrap();
        assert_eq!(refused.error_response().status(), StatusCode::FORBIDDEN);
    }

    async fn article() -> Markup<'static> {
        html! { <h1>"Title"</h1><p>"Hello " <a href="/x">"there"</a></p><script>"x()"</script> }
    }

    #[actix_web::test]
    async fn accept_text_markdown_gets_markdown() {
        let on = test::init_service(App::new().route("/", web::get().to(article))).await;
        let off = test::init_service(
            App::new()
                .app_data(Data::new(Security {
                    markdown: false,
                    ..Default::default()
                }))
                .route("/", web::get().to(article)),
        )
        .await;
        let get = |accept: &'static str| {
            test::TestRequest::get()
                .uri("/")
                .insert_header(("accept", accept))
                .to_request()
        };

        let res = test::call_service(&on, get("text/markdown, text/html;q=0.5")).await;
        assert_eq!(
            res.headers().get("content-type").unwrap(),
            "text/markdown; charset=utf-8"
        );
        assert_eq!(res.headers().get("vary").unwrap(), "Accept");
        assert_eq!(test::read_body(res).await, "# Title\n\nHello [there](/x)\n");

        for (app, accept) in [
            (&on, "text/html,*/*;q=0.8"),
            (&on, "text/markdown;q=0"),
            (&off, "text/markdown"),
        ] {
            let res = test::call_service(app, get(accept)).await;
            assert_eq!(
                res.headers().get("content-type").unwrap(),
                "text/html; charset=utf-8",
                "{accept}"
            );
            assert!(test::read_body(res).await.starts_with(b"<h1>Title</h1>"));
        }
    }
}
