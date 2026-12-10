//! Allocation budgets: a deterministic performance test that runs in CI.
//!
//! Timings vary between machines; the number of heap allocations a render makes does
//! not. Each test counts them on its own thread and fails if a change makes rendering
//! allocate more. When an optimisation lowers a count, lower the budget with it.
//! Timings are in `benches/render.rs`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ramen::{Ctx, Markup, html};

struct Counting;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        COUNT.with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Allocations (and reallocations) made while building and rendering one page, in
/// steady state: a first render teaches each template its size, as on a server.
fn count(page: impl Fn() -> Markup<'static>, ctx: &Ctx) -> usize {
    drop(page().render(ctx));
    let before = COUNT.with(Cell::get);
    let out = std::hint::black_box(page().render(ctx));
    let n = COUNT.with(Cell::get) - before;
    drop(out);
    n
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
            <body><h1>"Hello"</h1><p>"A static page, " <a href="/docs">"with a link"</a>"."</p></body>
        </html>
    }
}

fn list_page(n: usize) -> Markup<'static> {
    let rows: Vec<Markup<'static>> = (0..n)
        .map(|i| {
            let name = format!("<user {i}>");
            let url = format!("/users/{i}");
            html! { <li><a href={url}>{name}</a>" #" {i}</li> }
        })
        .collect();
    html! { <ul>{rows}</ul> }
}

/// The budget: fails above it, and says so when the count dropped well below,
/// so the budget gets tightened instead of silently going stale.
fn within(name: &str, actual: usize, budget: usize) {
    eprintln!("{name}: {actual} allocations (budget {budget})");
    assert!(
        actual <= budget,
        "{name}: {actual} allocations, budget {budget}: rendering got more expensive"
    );
    if actual * 2 < budget {
        eprintln!("{name}: {actual} allocations, far under budget {budget}: lower it");
    }
}

#[test]
fn static_page_allocations() {
    // The template closure captures nothing, so its Box is free, and the buffer is
    // reserved once at the size this template rendered before: one allocation.
    within("static page", count(static_page, &html_ctx()), 1);
}

#[test]
fn dynamic_values_do_not_allocate_per_value() {
    let page = || {
        let (a, b, c) = ("<a>", "x&y", "\"q\"");
        html! { <p title={a}>{a}{b}{c}{a}{b}{c}</p> }
    };
    // The buffer, plus the Box of a capturing closure. Strings are escaped straight
    // into the buffer: no allocation per value.
    within("six values", count(page, &html_ctx()), 2);
}

#[test]
fn a_list_costs_a_bounded_amount_per_row() {
    let ctx = html_ctx();
    // Measure building the rows apart: that cost is the caller's (format!, Vec).
    let base = count(|| html! { <ul>{Vec::<Markup<'static>>::new()}</ul> }, &ctx);
    let small = count(|| list_page(10), &ctx);
    let large = count(|| list_page(1000), &ctx);
    // Per row: the caller's two format! strings and the Box of the row's closure.
    // ramen adds nothing: `{i}` is formatted on the stack, the buffer is reserved once.
    let per_row = (large - small) as f64 / 990.0;
    eprintln!(
        "list: {per_row:.2} allocations per row (base {base}, 10 rows {small}, 1000 rows {large})"
    );
    assert!(
        per_row <= 3.0,
        "{per_row:.2} allocations per row (base {base}, 10 rows {small}, 1000 rows {large})"
    );
}

#[test]
fn markdown_rendering_costs_no_more_than_html() {
    let html = count(|| list_page(100), &html_ctx());
    let md = count(|| list_page(100), &md_ctx());
    eprintln!("list of 100: html {html}, markdown {md} allocations");
    // Elements rewritten in Markdown (links, list items) borrow a spare string and
    // give it back, so the Markdown path allocates no more than the HTML one.
    assert!(md <= html, "markdown {md} against html {html}");
    within("markdown static page", count(static_page, &md_ctx()), 1);
}
