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
    error::{ErrorForbidden, ErrorInternalServerError, InternalError},
    http::header::{self, HeaderMap, HeaderName, HeaderValue},
    middleware::Next,
    web::{Bytes, Data},
};

use crate::{Ctx, Markup};

/// Security policy. `Default` is strict; loosen it field by field.
#[derive(Clone)]
pub struct Security {
    /// Content-Security-Policy; `{nonce}` is replaced by the request nonce.
    pub csp: String,
    /// Refuse cross-origin POST/PUT/PATCH/DELETE coming from a browser.
    pub csrf: bool,
    /// Origins whose cross-origin requests are accepted anyway, as browsers send them
    /// in `Origin`: `"https://app.example.com"`. Scheme, host and port must all match.
    pub allowed_origins: Vec<String>,
    /// Extra headers set on every response.
    pub headers: Vec<(HeaderName, HeaderValue)>,
    /// Answer `Accept: text/markdown` with the Markdown rendering of the page.
    pub markdown: bool,
    /// Where browsers send a report when the policy blocks something, such as
    /// `"https://reports.example.com/csp"`. Adds `report-to` and `report-uri` to the
    /// policy and the `Reporting-Endpoints` header. `None` by default.
    pub report_to: Option<String>,
}

impl Default for Security {
    fn default() -> Self {
        let h = |n, v| (HeaderName::from_static(n), HeaderValue::from_static(v));
        Self {
            csp: "default-src 'self'; script-src 'self' 'nonce-{nonce}' 'strict-dynamic'; \
                  style-src 'self' 'nonce-{nonce}'; object-src 'none'; base-uri 'self'; \
                  form-action 'self'; frame-ancestors 'none'; \
                  require-trusted-types-for 'script'"
                .into(),
            csrf: true,
            allowed_origins: Vec::new(),
            markdown: true,
            report_to: None,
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
fn is_cross_origin(req: &ServiceRequest, allowed: &[String]) -> bool {
    if req.method().is_safe() {
        return false;
    }
    let header = |name| {
        req.headers()
            .get(name)
            .and_then(|v: &HeaderValue| v.to_str().ok())
    };
    let origin = header("origin");
    let listed = |o: &str| {
        allowed
            .iter()
            .any(|a| a.trim_end_matches('/').eq_ignore_ascii_case(o))
    };
    if origin.is_some_and(listed) {
        return false;
    }
    match (header("sec-fetch-site"), origin) {
        (Some(site), _) => !matches!(site, "same-origin" | "none"),
        // An origin is scheme, host and port: `http://` posting to an `https://` site
        // is another origin, even on the same host.
        (None, Some(origin)) => {
            let info = req.connection_info();
            !origin.eq_ignore_ascii_case(&format!("{}://{}", info.scheme(), info.host()))
        }
        (None, None) => false,
    }
}

/// Middleware: use with `actix_web::middleware::from_fn`.
pub async fn security(
    req: ServiceRequest,
    next: Next<impl MessageBody + 'static>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let data = req.app_data::<Data<Security>>().cloned();
    let cfg = data.as_ref().map_or(&*DEFAULT, |d| d.get_ref());

    // ponytail: if the OS random source fails, this 500 leaves without the headers.
    // Nothing sensible to protect then; handle it if it is ever seen.
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(ErrorInternalServerError)?;
    let nonce = format!("{:032x}", u128::from_ne_bytes(bytes));
    let mut policy = cfg.csp.replace("{nonce}", &nonce);
    // report-to for browsers that know the Reporting API, report-uri for the others
    // (Firefox); a browser that knows both uses report-to.
    let endpoint = match &cfg.report_to {
        Some(url) => {
            policy.push_str("; report-to csp; report-uri ");
            policy.push_str(url);
            Some(
                HeaderValue::from_str(&format!("csp=\"{url}\""))
                    .map_err(ErrorInternalServerError)?,
            )
        }
        None => None,
    };
    // The policy string becomes the header's bytes as is, without a second copy.
    let csp =
        HeaderValue::from_maybe_shared(Bytes::from(policy)).map_err(ErrorInternalServerError)?;
    let secure = |headers: &mut HeaderMap| {
        headers.insert(header::CONTENT_SECURITY_POLICY, csp.clone());
        if let Some(endpoint) = &endpoint {
            headers.insert(
                HeaderName::from_static("reporting-endpoints"),
                endpoint.clone(),
            );
        }
        for (name, value) in &cfg.headers {
            headers.insert(name.clone(), value.clone());
        }
    };

    // Error pages get the headers too: ours is built as a response, and an error
    // from further in carries a response that already has them.
    let mut res = if cfg.csrf && is_cross_origin(&req, &cfg.allowed_origins) {
        req.error_response(ErrorForbidden("cross-origin request refused"))
            .map_into_right_body()
    } else {
        req.extensions_mut().insert(Ctx {
            nonce,
            markdown: false,
        });
        match next.call(req).await {
            Ok(res) => res.map_into_left_body(),
            Err(err) => {
                let mut page = err.error_response();
                secure(page.headers_mut());
                return Err(InternalError::from_response(err, page).into());
            }
        }
    };
    secure(res.headers_mut());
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
            test::call_service(&app, req.to_request())
        };
        assert_eq!(post(Some("same-origin")).await.status(), StatusCode::OK);
        assert_eq!(post(None).await.status(), StatusCode::OK); // curl, API client
        let refused = post(Some("cross-site")).await;
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
        assert_secured(refused.headers());
    }

    /// The headers every response must carry, error pages included.
    fn assert_secured(headers: &HeaderMap) {
        let csp = headers.get(header::CONTENT_SECURITY_POLICY);
        let csp = csp.and_then(|v| v.to_str().ok()).unwrap_or_default();
        assert!(csp.contains("frame-ancestors 'none'"), "{csp:?}");
        assert!(csp.contains("'nonce-"), "{csp:?}");
        assert!(csp.contains("'strict-dynamic'"), "{csp:?}");
        assert!(
            csp.contains("require-trusted-types-for 'script'"),
            "{csp:?}"
        );
        assert!(!csp.contains("report-"), "no reports unless asked: {csp:?}");
        assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    }

    #[actix_web::test]
    async fn errors_from_inner_middleware_get_the_headers() {
        // Wrapped first, so it runs inside `security` and fails before the handler.
        let app = test::init_service(
            App::new()
                .wrap(from_fn(
                    |_: ServiceRequest, _: Next<actix_web::body::BoxBody>| async {
                        Err::<ServiceResponse, _>(actix_web::error::ErrorBadRequest("nope"))
                    },
                ))
                .wrap(from_fn(security))
                .route("/", web::get().to(page)),
        )
        .await;
        let req = test::TestRequest::get().uri("/").to_request();
        // The error reaches actix as an error; the page it sends is this one.
        let page = test::try_call_service(&app, req)
            .await
            .err()
            .unwrap()
            .error_response();
        assert_eq!(page.status(), StatusCode::BAD_REQUEST);
        assert_secured(page.headers());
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

    /// One request against `is_cross_origin`, on host `example.com` over http.
    fn refused(
        method: &str,
        site: Option<&str>,
        origin: Option<&str>,
        extra: &[(&str, &str)],
        allowed: &[&str],
    ) -> bool {
        let mut req = test::TestRequest::default()
            .method(method.parse().unwrap())
            .insert_header(("host", "example.com"));
        if let Some(site) = site {
            req = req.insert_header(("sec-fetch-site", site.to_owned()));
        }
        if let Some(origin) = origin {
            req = req.insert_header(("origin", origin.to_owned()));
        }
        for &(name, value) in extra {
            req = req.insert_header((name.to_owned(), value.to_owned()));
        }
        let allowed: Vec<String> = allowed.iter().map(|a| a.to_string()).collect();
        is_cross_origin(&req.to_srv_request(), &allowed)
    }

    #[::core::prelude::v1::test]
    fn safe_methods_are_never_refused() {
        for method in ["GET", "HEAD", "OPTIONS", "TRACE"] {
            for site in [None, Some("cross-site"), Some("same-site")] {
                assert!(
                    !refused(method, site, Some("https://evil.test"), &[], &[]),
                    "{method} {site:?}"
                );
            }
        }
    }

    #[::core::prelude::v1::test]
    fn sec_fetch_site_decides_for_unsafe_methods() {
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            for (site, expected) in [
                ("same-origin", false),
                ("none", false),
                ("same-site", true),
                ("cross-site", true),
                ("something-new", true),
                ("", true),
            ] {
                // Origin cannot overrule Sec-Fetch-Site, in either direction.
                for origin in [None, Some("http://example.com"), Some("https://evil.test")] {
                    assert_eq!(
                        refused(method, Some(site), origin, &[], &[]),
                        expected,
                        "{method} {site:?} {origin:?}"
                    );
                }
            }
        }
    }

    #[::core::prelude::v1::test]
    fn origin_fallback_compares_scheme_host_and_port() {
        for (origin, expected) in [
            ("http://example.com", false),
            ("HTTP://EXAMPLE.COM", false),
            ("https://example.com", true),     // other scheme
            ("http://example.com:8080", true), // other port
            ("http://sub.example.com", true),
            ("http://example.com.evil.test", true),
            ("http://evil.test", true),
            ("null", true), // sandboxed frames, data: URLs
            ("example.com", true),
            ("", true),
        ] {
            assert_eq!(
                refused("POST", None, Some(origin), &[], &[]),
                expected,
                "{origin:?}"
            );
        }
        // Neither header: not a browser, so no ambient cookies to abuse.
        assert!(!refused("POST", None, None, &[], &[]));
    }

    #[::core::prelude::v1::test]
    fn origin_fallback_follows_the_proxy_headers() {
        let proxied = [
            ("x-forwarded-proto", "https"),
            ("x-forwarded-host", "app.example.com"),
        ];
        assert!(!refused(
            "POST",
            None,
            Some("https://app.example.com"),
            &proxied,
            &[]
        ));
        assert!(refused(
            "POST",
            None,
            Some("http://example.com"),
            &proxied,
            &[]
        ));
    }

    #[::core::prelude::v1::test]
    fn allowed_origins_let_listed_sites_through_and_nothing_else() {
        let allowed = ["https://partner.test/", "https://app.example.org"];
        for site in [Some("cross-site"), Some("same-site"), None] {
            for (origin, expected) in [
                (Some("https://partner.test"), false), // trailing slash in the list is ignored
                (Some("HTTPS://APP.EXAMPLE.ORG"), false),
                (Some("http://partner.test"), true), // scheme is part of the origin
                (Some("https://partner.test:8443"), true),
                (Some("https://partner.test.evil.test"), true),
                (Some("https://evil.test"), true),
                (Some("null"), true),
            ] {
                assert_eq!(
                    refused("POST", site, origin, &[], &allowed),
                    expected,
                    "{site:?} {origin:?}"
                );
            }
        }
        // The list needs an Origin header to match: no header, no exception.
        assert!(refused("POST", Some("cross-site"), None, &[], &allowed));
    }

    #[actix_web::test]
    async fn every_response_is_secured_and_nonces_never_repeat() {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(security))
                .route("/", web::get().to(page)),
        )
        .await;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..50 {
            let res =
                test::call_service(&app, test::TestRequest::get().uri("/").to_request()).await;
            assert_secured(res.headers());
            let body = test::read_body(res).await;
            let body = std::str::from_utf8(&body).unwrap();
            let nonce = body.split('"').nth(1).unwrap().to_owned();
            assert!(nonce.chars().all(|c| c.is_ascii_hexdigit()), "{nonce}");
            assert!(seen.insert(nonce), "nonce reused");
        }
        // A route that does not exist still gets the headers.
        let res =
            test::call_service(&app, test::TestRequest::get().uri("/nope").to_request()).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        assert_secured(res.headers());
    }

    #[actix_web::test]
    async fn the_configuration_is_honoured() {
        let mut cfg = Security {
            csrf: false,
            csp: "script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; frame-ancestors 'none'"
                .into(),
            ..Default::default()
        };
        cfg.headers
            .retain(|(name, _)| name.as_str() != "strict-transport-security");
        cfg.headers.push((
            HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=()"),
        ));
        let app = test::init_service(
            App::new()
                .app_data(Data::new(cfg))
                .wrap(from_fn(security))
                .route("/", web::post().to(page)),
        )
        .await;
        let req = test::TestRequest::post()
            .uri("/")
            .insert_header(("sec-fetch-site", "cross-site"))
            .to_request();
        let res = test::call_service(&app, req).await;
        assert_eq!(res.status(), StatusCode::OK, "csrf: false");
        let headers = res.headers();
        assert!(headers.get("strict-transport-security").is_none());
        assert_eq!(headers.get("permissions-policy").unwrap(), "camera=()");
        let csp = headers.get(header::CONTENT_SECURITY_POLICY).unwrap();
        let csp = csp.to_str().unwrap().to_owned();
        assert!(!csp.contains("{nonce}"), "{csp}");
        let body = test::read_body(res).await;
        let nonce = std::str::from_utf8(&body)
            .unwrap()
            .split('"')
            .nth(1)
            .unwrap();
        assert_eq!(csp.matches(&format!("'nonce-{nonce}'")).count(), 2, "{csp}");
    }

    #[actix_web::test]
    async fn violation_reports_go_to_the_configured_endpoint() {
        let url = "https://reports.example.com/csp";
        let app = test::init_service(
            App::new()
                .app_data(Data::new(Security {
                    report_to: Some(url.into()),
                    ..Default::default()
                }))
                .wrap(from_fn(security))
                .route("/", web::get().to(page)),
        )
        .await;
        // The page and an error page alike.
        for uri in ["/", "/missing"] {
            let res =
                test::call_service(&app, test::TestRequest::get().uri(uri).to_request()).await;
            let headers = res.headers();
            let csp = headers.get(header::CONTENT_SECURITY_POLICY).unwrap();
            let csp = csp.to_str().unwrap();
            assert!(
                csp.ends_with(&format!("; report-to csp; report-uri {url}")),
                "{uri}: {csp}"
            );
            assert!(csp.contains("'strict-dynamic'"), "{csp}");
            let endpoints = headers.get("reporting-endpoints").unwrap();
            assert_eq!(endpoints, &format!("csp=\"{url}\""), "{uri}");
        }
    }

    #[actix_web::test]
    async fn allowed_origins_work_through_the_middleware() {
        let app = test::init_service(
            App::new()
                .app_data(Data::new(Security {
                    allowed_origins: vec!["https://partner.test".into()],
                    ..Default::default()
                }))
                .wrap(from_fn(security))
                .route("/", web::post().to(page)),
        )
        .await;
        let post = |origin: &'static str| {
            test::TestRequest::post()
                .uri("/")
                .insert_header(("sec-fetch-site", "cross-site"))
                .insert_header(("origin", origin))
                .to_request()
        };
        let ok = test::call_service(&app, post("https://partner.test")).await;
        assert_eq!(ok.status(), StatusCode::OK);
        let no = test::call_service(&app, post("https://evil.test")).await;
        assert_eq!(no.status(), StatusCode::FORBIDDEN);
        assert_secured(no.headers());
    }

    #[::core::prelude::v1::test]
    fn accept_header_matrix() {
        for (accept, expected) in [
            ("text/markdown", true),
            ("TEXT/MARKDOWN", true),
            ("text/html, text/markdown", true),
            (" text/markdown ; charset=utf-8", true),
            ("text/markdown;q=0.1", true),
            ("text/markdown;q=0", false),
            ("text/markdown; q=0.0", false),
            ("text/markdown-extra", false),
            ("text/*", false),
            ("*/*", false),
            ("text/html", false),
            ("", false),
        ] {
            let req = test::TestRequest::default()
                .insert_header(("accept", accept))
                .to_http_request();
            assert_eq!(wants_markdown(&req), expected, "{accept:?}");
        }
        assert!(!wants_markdown(
            &test::TestRequest::default().to_http_request()
        ));
    }
}
