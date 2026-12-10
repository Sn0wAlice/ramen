//! Timings: `cargo bench`. The baseline the roadmap's performance work is measured
//! against (P1). Allocation counts, which do not depend on the machine, are
//! checked in `tests/alloc.rs`.
//!
//! No benchmark framework: each case runs in samples of about 10 ms, and the median
//! of 25 samples is reported. Compare runs on the same machine, not across machines.
//! `cargo bench -- list` runs only the cases whose name contains `list`.

use std::hint::black_box;
use std::time::{Duration, Instant};

use actix_web::{App, middleware::from_fn, test, web};
use ramen::{Ctx, Markup, html};

const SAMPLES: usize = 25;
const SAMPLE_TIME: Duration = Duration::from_millis(10);

/// Median and fastest time per iteration of `f`.
fn measure(mut f: impl FnMut()) -> (Duration, Duration) {
    // Warm up and find how many iterations fill one sample.
    let mut iters = 1u32;
    loop {
        let start = Instant::now();
        for _ in 0..iters {
            f();
        }
        if start.elapsed() >= SAMPLE_TIME || iters >= 1 << 24 {
            break;
        }
        iters *= 2;
    }
    let mut samples: Vec<Duration> = (0..SAMPLES)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..iters {
                f();
            }
            start.elapsed() / iters
        })
        .collect();
    samples.sort();
    (samples[SAMPLES / 2], samples[0])
}

fn report(filter: &Option<String>, name: &str, bytes: usize, f: impl FnMut()) {
    if filter.as_deref().is_some_and(|w| !name.contains(w)) {
        return;
    }
    let (median, min) = measure(f);
    let throughput = if bytes > 0 {
        format!("{:>8.0} MB/s", bytes as f64 / median.as_secs_f64() / 1e6)
    } else {
        String::new()
    };
    println!("{name:<34} {median:>12.2?} {min:>12.2?} {throughput}");
}

fn html_ctx() -> Ctx {
    Ctx {
        nonce: "0123456789abcdef0123456789abcdef".into(),
        markdown: false,
    }
}

fn md_ctx() -> Ctx {
    Ctx {
        nonce: String::new(),
        markdown: true,
    }
}

fn static_page() -> Markup<'static> {
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head><title>"ramen"</title><style>"body{margin:0}"</style></head>
            <body>
                <h1>"Hello"</h1>
                <p>"A static page, " <a href="/docs">"with a link"</a>"."</p>
                <form method="post" action="/save">
                    <input name="email" type="email" required />
                    <button type="submit">"Save"</button>
                </form>
            </body>
        </html>
    }
}

fn list_page(rows: &[(String, String)]) -> Markup<'static> {
    let items: Vec<Markup<'static>> = rows
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, (name, url))| html! { <li><a href={url}>{name}</a>" #" {i}</li> })
        .collect();
    html! { <main><h1>"Users"</h1><ul>{items}</ul></main> }
}

fn rows(n: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|i| {
            (
                format!("User {i} <admin> & \"co\""),
                format!("/users/{i}?tab=info"),
            )
        })
        .collect()
}

fn main() {
    // `cargo bench` passes `--bench`; anything else is a name filter.
    let filter = std::env::args().skip(1).find(|a| !a.starts_with("--"));
    println!(
        "{:<34} {:>12} {:>12}",
        "case", "median/iter", "fastest/iter"
    );

    let ctx = html_ctx();
    let out = static_page().render(&ctx);
    report(&filter, "static page, html", out.len(), || {
        black_box(static_page().render(black_box(&ctx)));
    });
    let md = md_ctx();
    report(&filter, "static page, markdown", 0, || {
        black_box(static_page().render(black_box(&md)));
    });

    for n in [10, 1000] {
        let data = rows(n);
        let size = list_page(&data).render(&ctx).len();
        report(&filter, &format!("list of {n}, html"), size, || {
            black_box(list_page(black_box(&data)).render(&ctx));
        });
        report(&filter, &format!("list of {n}, markdown"), 0, || {
            black_box(list_page(black_box(&data)).render(&md));
        });
    }

    // Escaping alone: 64 KiB of text where one byte in eight must be escaped.
    let text: String = "Fish & chips <for> \"two\" 'please' ".repeat(64 * 1024 / 34);
    report(&filter, "escape 64 KiB of text", text.len(), || {
        let mut buf = String::with_capacity(text.len() * 2);
        ramen::escape(black_box(&text), &mut buf);
        black_box(buf);
    });
    let clean: String = "plain words with nothing to escape ".repeat(64 * 1024 / 35);
    report(&filter, "escape 64 KiB, nothing to do", clean.len(), || {
        let mut buf = String::with_capacity(clean.len());
        ramen::escape(black_box(&clean), &mut buf);
        black_box(buf);
    });

    // A whole request through actix: routing, the security middleware, rendering.
    actix_web::rt::System::new().block_on(async {
        let app = test::init_service(
            App::new()
                .wrap(from_fn(ramen::actix::security))
                .route("/", web::get().to(|| async { static_page() }))
                .route("/bare", web::get().to(|| async { "ok" })),
        )
        .await;
        for (name, uri) in [
            ("request: page + middleware", "/"),
            ("request: middleware only", "/bare"),
        ] {
            if filter.as_deref().is_some_and(|w| !name.contains(w)) {
                continue;
            }
            // Async calls cannot sit in the timing closure, so time batches by hand.
            let mut samples = Vec::with_capacity(SAMPLES);
            let batch = 2000u32;
            for round in 0..=SAMPLES {
                let start = Instant::now();
                for _ in 0..batch {
                    let req = test::TestRequest::get().uri(uri).to_request();
                    black_box(test::call_service(&app, req).await);
                }
                if round > 0 {
                    samples.push(start.elapsed() / batch); // round 0 is the warm-up
                }
            }
            samples.sort();
            println!(
                "{name:<34} {:>12.2?} {:>12.2?}",
                samples[SAMPLES / 2],
                samples[0]
            );
        }
    });
}
