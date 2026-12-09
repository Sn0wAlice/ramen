# Architecture

## The pieces

| Path | Role |
| --- | --- |
| `macros/` | The `ramen-macros` crate: the `html!` and `html_file!` procedural macros. Compile time only. |
| `src/lib.rs` | The `ramen` crate core: `Markup`, `Ctx`, escaping, the `Render` and `AttrValue` traits. No web framework. |
| `src/actix.rs` | The actix-web layer (feature `actix`, on by default): the security middleware and `Responder` for `Markup`. |
| `cli/` | The `ramen` command-line tool: `ramen add`, and the [MCP server](MCP) for AI agents. Embeds the registry and the component docs. See [CLI](CLI). |
| `registry/` | The components, their index `registry.json`, and `ramen.css`. Compiled into the library as `ramen::ui` (feature `ui`, on by default), and embedded in the CLI so `ramen add` can copy them into an application. One set of files for both. |
| `examples/demo/` | The guestbook demo. |
| `docs/` | This documentation. |

The core does not depend on actix. Only `src/actix.rs` does, so supporting
another framework means writing one more file like it.

## From `html!` to the response

```
page.html          compile time   html_file! reads the file and rewrites it
   |               into the form html! accepts (text becomes string literals)
   v
html! { ... }      compile time   macros/src/lib.rs
   |  parsed by rstml into a tree of elements, attributes, text, {blocks}
   |  security rules applied per tag and attribute
   v
Markup             a closure: FnOnce(&mut String, &Ctx)
   |
   |  request time
   v
security middleware   creates the nonce, stores a Ctx in the request
   v
your handler          returns Markup
   v
Responder             reads the Ctx, runs the closure, gets a String
   v
security middleware   adds the CSP (same nonce) and the other headers
```

### Compile time: the macro

`html!` hands its tokens to [rstml](https://crates.io/crates/rstml), the HTML
parser also used by Leptos, and gets a tree back. ramen then walks the tree and
generates Rust code:

- **Static HTML** (tags, literal attributes, quoted text) is escaped right away
  and merged into as few string literals as possible. At runtime it is a single
  `push_str`.
- **Dynamic values** (`{expr}`) become a call to a trait method that escapes
  the value for the place it appears in.
- **Security rules** run here: a nonce is added to `<script>` and `<style>`,
  `onclick`-style attributes are rejected with a compile error, and so on.
  See [Security](Security).
- **Capitalised tags** are components and become a struct literal plus a call
  to `.render()`. See [Components](Components).

Because the rules live in the code generator, a template cannot forget them:
there is no "safe" function to remember to call.

`html_file!` is a thin front end on the same generator. It reads the file,
drops comments, turns text and `<script>` / `<style>` bodies into string
literals, and leaves tags and `{...}` blocks untouched. From there the path is
identical, so a file template and an inline one cannot behave differently on
security. The macro also registers the file with the compiler, so editing it
triggers a rebuild.

### Runtime: `Markup` and `Ctx`

`html!` returns a `Markup`. It is not a string: it is a boxed closure that
writes HTML into a buffer when given a `Ctx`.

```rust
pub struct Ctx {
    pub nonce: String,
}
```

`Ctx` holds what a template needs from the current request. Today that is only
the CSP nonce. Rendering is lazy for this reason: the nonce is created per
request, after the template code was compiled and often after the `Markup`
value was built.

`Markup::render(self, &Ctx) -> String` runs the closure. In an actix handler you
never call it: returning the `Markup` is enough.

### Two traits decide how values are written

| Trait | Used for | Implemented by |
| --- | --- | --- |
| `Render` | `{value}` in element content | strings, numbers, `char`, `bool`, `Markup`, `Raw`, `Option<T>`, `Vec<T>` |
| `AttrValue` | `attr={value}` | strings, numbers, `char`, `bool` (toggles the attribute), `Option<T>` (omits it when `None`) |

A type that implements neither cannot be put in a template: that is a compile
error, not a runtime surprise.

## Dependencies

| Crate | Why |
| --- | --- |
| `rstml`, `syn`, `quote`, `proc-macro2` | Parsing and code generation in the macro. |
| `actix-web` | Optional, behind the `actix` feature. |
| `getrandom` | The nonce, from the operating system's random source. Only with `actix`. |
