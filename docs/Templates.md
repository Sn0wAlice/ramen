# Templates

A template is HTML with Rust values in braces. It can live in two places, and
both compile to the same thing, a [`Markup`](Architecture), under the same
[security rules](Security):

| | Where | Best for |
| --- | --- | --- |
| `html_file!("path.html")` | A real `.html` file | Pages, layouts, anything a designer touches. |
| `html! { ... }` | Inline in Rust | Small pieces: a list item, a conditional badge. |

## HTML files

```html
<!-- templates/profile.html -->
<section class="profile">
  <h1>Hello, {user.name}</h1>
  <p>{user.posts} posts</p>
  <a href={user.website}>Website</a>
</section>
```

```rust
use ramen::{Markup, html_file};

fn profile(user: User) -> Markup<'static> {
    html_file!("templates/profile.html")
}
```

**How values get in.** There is no context object to fill. `{...}` in the file
is Rust, compiled as if the file were pasted where `html_file!` is called. The
function's arguments and local variables are the template's variables. A typo
in a name, or a value of the wrong type, is a compile error.

**The path** is relative to the crate root (the folder with `Cargo.toml`).

**The file is ordinary HTML:**

- Text is written without quotes: `<h1>Hello, {name}</h1>`.
- Comments (`<!-- -->`) are removed from the output.
- `<script>` and `<style>` contain normal JavaScript and CSS, braces included.
- Entities are kept as you wrote them (`&amp;`, `&copy;`).
- Whitespace and indentation are kept as they are.
- Components work the same way: `<Button kind="submit">Save</Button>`.

**Files are compiled into the binary.** There is nothing to deploy next to the
executable and nothing read from disk at runtime. The cost: changing a template
means recompiling (cargo does it automatically when the file changes). There is
no hot reload yet, see the [roadmap](Roadmap).

**Things to know:**

| | |
| --- | --- |
| A literal `{` in text | Write `{"{"}`. Inside `<script>` and `<style>` braces need nothing. |
| Attribute values | Quote them: `type="text"`, not `type=text`. |
| Errors in the file | Reported on the `html_file!` call with the file name, not yet with a line number. |

## Inline templates

The same syntax, inside Rust. The one difference: text goes in double quotes,
because it is a Rust string.

```rust
use ramen::html;

let user = "Ada";
let page = html! {
    <section class="profile">
        <h1>"Hello, " {user}</h1>
    </section>
};
```

The two mix freely: build a small piece with `html!`, then use it as a value in
a file template.

The rest of this page applies to both forms. Examples use the inline form;
in a file, drop the quotes around text.

## Text

Inline, write text in double quotes. It is a Rust string, so any character is
fine, and it is escaped at compile time. In a file, text is plain HTML.

```rust
html! { <p>"Fish & chips < 5 EUR"</p> }   // <p>Fish &amp; chips &lt; 5 EUR</p>
```

Inline, whitespace between nodes is dropped. Put the spaces you want inside the
quotes: `"Hello, " {user}`. In a file, whitespace is kept.

## Values

Braces hold any Rust expression. The value is escaped when the page renders.

```rust
html! { <p>{user.name} " has " {user.posts.len()} " posts"</p> }
```

Accepted types: `&str`, `String`, numbers, `char`, `bool`, another `Markup`,
`Option<T>` (nothing when `None`) and `Vec<T>` (each item in order).

## Attributes

```rust
html! {
    <input class="input" name={field} value={current} required disabled={locked}>
    <a href={profile_url} title={None::<&str>}>"Profile"</a>
}
```

| Form | Result |
| --- | --- |
| `class="input"` | Static, written as-is (escaped at compile time). |
| `required` | A bare attribute. |
| `value={expr}` | Dynamic, escaped at render time. |
| `disabled={bool}` | Present when `true`, absent when `false`. |
| `title={option}` | Absent when `None`. |

Dynamic values in URL attributes (`href`, `src`, `action`, `formaction`,
`poster`, `cite`, `data`, `ping`) are filtered: see
[Security](Security#url-allowlist).

Void elements (`<br>`, `<img>`, `<input>`, `<meta>`, `<link>`, ...) need no
closing tag or slash.

## Conditions and lists

There is no `if` or `for` syntax inside the macro. Use Rust, then insert the
result:

```rust
let badge = user.is_admin.then(|| html! { <span class="badge">"admin"</span> });
let rows: Vec<_> = users.iter().map(|u| html! { <li>{u.name.clone()}</li> }).collect();

html! {
    <h1>{user.name} {badge}</h1>
    <ul>{rows}</ul>
}
```

`Option<Markup>` renders nothing when `None`; `Vec<Markup>` renders each item.

## Composing templates

A function that returns `Markup` is a reusable piece of page:

```rust
fn layout(title: &'static str, body: Markup<'static>) -> Markup<'static> {
    html! {
        <!DOCTYPE html>
        <html lang="en">
            <head><title>{title}</title></head>
            <body>{body}</body>
        </html>
    }
}
```

For pieces with several options, write a [component](Components).

## Scripts and styles

The body of `<script>` and `<style>` is static: a quoted string inline, plain
code in a file. It is written without HTML escaping (escaping would break the
code), so it cannot contain values:

```rust
html! {
    <style>".note { color: gray }"</style>
    <script>"document.title = 'ready';"</script>
}
```

To hand data to a script, put it in a `data-` attribute, where it is escaped,
and read it from the script:

```rust
html! {
    <div id="app" data-user={user.name}></div>
    <script>"const user = document.querySelector('#app').dataset.user;"</script>
}
```

For structured data, render a JSON block with `Json(id, json)`. It takes JSON
text, from `serde_json::to_string` or any serializer, and writes it so that
nothing in it can close the block:

```rust
use ramen::Json;
let json = serde_json::to_string(&user)?;
html! {
    {Json("user", json)}
    <script>"const user = JSON.parse(document.getElementById('user').textContent);"</script>
}
```

Both tags receive the CSP nonce automatically. See [Security](Security#csp-nonce).
The JSON block is data, not code, so it has none and needs none.

## Images as data: URLs

Dynamic URLs refuse `data:`. For an image you hold as bytes (an avatar from the
database), `DataImage::encode` builds the URL, typed from the bytes' signature:
PNG, JPEG, GIF or WebP, never SVG. It returns `None` for anything else.

```rust
use ramen::DataImage;
let avatar = DataImage::encode(&bytes); // Option<DataImage<String>>
html! { <img src={avatar} alt="" /> }   // no src attribute when None
```

`DataImage(url)` takes a URL you already have, and checks it: `#` unless it is
`data:image/png|jpeg|gif|webp;base64,` followed by base64. In the Markdown
rendering, such an image keeps only its alt text.

## Raw HTML

`Raw` writes a string without escaping. It is the one escape hatch: use it only
for HTML you produced yourself or sanitised. For JSON data and images, `Json`
and `DataImage` above do the job without it.

```rust
use ramen::Raw;
html! { <article>{Raw(rendered_markdown)}</article> }
```

## What does not compile

| Template | Why |
| --- | --- |
| `<button onclick="go()">` | Inline event handlers are blocked by the CSP. Use `addEventListener` in a script. |
| `<script nonce="abc">` | The nonce is managed by ramen. |
| `<script>"... </script> ..."</script>` | The body would close its own element. |
| `<p>{some_struct}</p>` | The type implements neither `Render` nor `AttrValue`. |
| `<div {..attrs}>` | Attribute spreading is not supported. |
