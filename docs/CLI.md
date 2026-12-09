# CLI

`ramen` is a small command-line tool that copies components from the registry
into your project, so you can change them. You do not need it to use
components: they are all in `ramen::ui` already. See
[Components](Components#the-model). It is the `cli/` crate of this repository.

## Install

From a checkout of the repository:

```bash
cargo install --path cli
```

This installs a binary named `ramen`. It is not published on crates.io yet.

## `ramen list`

Prints the components the CLI can add.

```
alert    A callout that tells the user something happened: a form was not saved, an action succeeded, a warning applies.
badge    A small pill-shaped label for a status, a count or a tag, shown inline next to other content.
button   A clickable button with five visual variants.
card     A bordered container with a title, an optional description, a body and an optional footer.
dialog   A modal dialog that needs no JavaScript.
field    One row of a form: a label, the control you put inside it, and an optional hint or error message under it.
input    A single-line text input, for text, email, URL, password and the other HTML input types.
```

The descriptions come from `registry/registry.json`. Props and examples for
each are in the [catalogue](Components#registry-catalogue).

## `ramen add`

```bash
ramen add button card dialog
```

Run it from the root of your project (the folder with `Cargo.toml`).

| Option | Default | Effect |
| --- | --- | --- |
| `--dir <path>` | `src/components` | Where the files go. |
| `--force` | off | Overwrite component files that already exist. |

### What it writes

| File | Behaviour |
| --- | --- |
| `<dir>/<component>.rs` | The component. Skipped if the file exists, unless `--force`. |
| `<dir>/ramen.css` | The styles for all components. Written once, never overwritten, even with `--force`. |
| `<dir>/mod.rs` | Created if missing, starting with `pub use ramen::ui::*;`. For each new component, a `pub mod` and a `pub use` line are appended. Existing content is kept. |

```
wrote    src/components/button.rs
wrote    src/components/card.rs
wrote    src/components/ramen.css
updated  src/components/mod.rs
```

### What it does not touch

Your edits. Once a file is in your project it is yours: running `ramen add`
again prints `kept` for it and moves on. `--force` is the explicit way to get
the registry version back, and it only applies to the components you name.

The CLI also never edits your `main.rs`, your `Cargo.toml` or your templates.

### After the first `add`

Two manual steps, once per project:

1. Declare the module in `main.rs` (or `lib.rs`) and import components from it
   instead of from `ramen::ui`:

   ```rust
   mod components;
   use components::{Button, Card};
   ```

   The module re-exports every library component, and the ones you copied
   replace them. `Card` above works even if you only added `button`.

2. Serve your copy of the stylesheet instead of the library one. `mod.rs`
   exposes it as `components::CSS`:

   ```rust
   #[get("/ramen.css")]
   async fn css() -> HttpResponse {
       HttpResponse::Ok()
           .content_type("text/css; charset=utf-8")
           .body(components::CSS)
   }
   ```

   ```html
   <link rel="stylesheet" href="/ramen.css">
   ```

### Errors

A name that is not in the registry stops the command before anything is
written, and lists the valid names:

```
unknown component "buton". Available: alert, badge, button, card, dialog, field, input
```

## `ramen mcp`

Runs the MCP server that exposes the registry to AI agents. It is started by
the agent, not by hand. See [MCP server](MCP).

## Where components come from

The registry is compiled into the binary: `ramen add` works offline and always
installs the versions that match the CLI you built. The other side of that:
getting newer components means rebuilding the CLI. A remote registry is on the
[roadmap](Roadmap).
