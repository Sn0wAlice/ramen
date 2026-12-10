# Agent guide

The short version of ramen, for an AI coding agent (or a human in a hurry).
Everything here is enforced by the compiler: if you get it wrong, `cargo check`
tells you. The MCP server returns this page from its `get_guide` tool: see
[MCP](MCP).

## What ramen is

A Rust HTML templating library for actix-web. Templates are HTML with Rust
values in braces, compiled into the binary. Escaping, URL filtering and CSP
nonces are applied by the template compiler, so you never call an escape
function.

## Writing a template

Two forms, same rules, both return `ramen::Markup<'static>`:

```rust
use ramen::{Markup, html, html_file};

// 1. A file. Path relative to the crate root. Preferred for pages and layouts.
fn page(title: String, body: Markup<'static>) -> Markup<'static> {
    html_file!("templates/page.html")   // the file uses {title} and {body}
}

// 2. Inline. For small pieces.
fn chip(label: String) -> Markup<'static> {
    html! { <span class="chip">{label}</span> }
}
```

`{...}` is a Rust expression evaluated in the scope of the macro call. There
is no context object: function arguments and locals are the template's
variables.

| | In a `.html` file | In `html! { }` |
| --- | --- | --- |
| Text | `<p>Hello</p>` | `<p>"Hello"</p>` (text must be quoted) |
| Whitespace | kept | dropped between nodes: write `"Hello, " {name}` |
| Literal `{` in text | `{"{"}` | inside the quotes, as-is |

## Values and attributes

- `{value}` accepts strings, numbers, `char`, `bool`, `Markup`, `Option<T>`
  (nothing when `None`), `Vec<T>` (each item).
- `attr={value}` accepts strings and numbers; a `bool` toggles the attribute;
  an `Option` omits it when `None`.
- Always quote literal attribute values: `type="text"`.
- There is no `if` / `for` in templates. Compute in Rust first:

```rust
let badge = user.admin.then(|| html! { <span>"admin"</span> });
let rows: Vec<_> = users.into_iter().map(|u| html! { <li>{u.name}</li> }).collect();
html! { <h1>{user.name} {badge}</h1> <ul>{rows}</ul> }
```

- Values are moved into the template. Clone what you need afterwards.

## What does not compile, and what to do instead

| Do not write | Write instead |
| --- | --- |
| `onclick="..."` or any `on*` attribute | A `<script>` using `addEventListener`. |
| `{value}` inside `<script>` or `<style>` | Put the value in a `data-` attribute and read it from the script. |
| `nonce="..."` | Nothing. The nonce is added to every `<script>` and `<style>`. |
| A custom escape or sanitise call | Nothing. `{value}` is already escaped. |
| `style="..."` attributes | CSS classes. Inline styles are blocked by the default CSP. |

A dynamic `href` / `src` / `action` only keeps relative URLs and `http`,
`https`, `mailto`, `tel`. Anything else, `javascript:` and `data:` included,
renders as `#`. That is intended: do not work around it. For an image held as
bytes, use `ramen::DataImage::encode(&bytes)`; for data a script needs, render
`ramen::Json("id", json_text)` and read it with `JSON.parse`.

`ramen::Raw(string)` writes HTML unescaped. Use it only for HTML the
application produced or sanitised, never for user input.

## Components

A capitalised tag is a component: a struct with `Default` and a
`render(self) -> Markup<'static>` method.

```rust
use ramen::ui::{Button, Card, Field, Input, button};

html! {
    <Card title="Sign in">
        <form method="post" action="/login">
            <Field label="Email" id="email">
                <Input name="email" kind="email" required />
            </Field>
            <Button kind="submit" variant={button::Variant::Primary}>"Sign in"</Button>
        </form>
    </Card>
}
```

- Props are struct fields: `title="x"` sets a `String`, `required` sets a
  `bool` to `true`, `variant={...}` takes an expression. Omitted props take
  their default. An unknown prop is a compile error.
- Content between the tags goes to the `children` field.
- Look up a component's props before using it: read its page
  (`Component-<Name>`) or its source in `registry/`.
- If the project has `src/components/mod.rs`, import from `components` instead
  of `ramen::ui`: it holds the project's own versions.
- To change how a component looks or behaves, copy it with `ramen add <name>`
  and edit the copy. Do not wrap it in workarounds.

## The actix side

```rust
use actix_web::{App, middleware::from_fn, web};

App::new()
    .wrap(from_fn(ramen::actix::security))                    // CSP, headers, CSRF
    .route("/ramen.css", web::get().to(ramen::actix::css))    // component styles
```

- Handlers return `Markup<'static>` directly.
- State-changing routes must be `POST` (or `PUT`, `PATCH`, `DELETE`): the
  middleware refuses those when they come from another origin. No CSRF token
  field is needed in forms.
- Link the stylesheet in the layout: `<link rel="stylesheet" href="/ramen.css">`.

## Checking your work

Run `cargo check`. Template mistakes are reported on the macro call, with the
file name for `.html` templates (no line number yet).
