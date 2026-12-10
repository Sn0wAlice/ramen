# CLI

`ramen` is a small command-line tool that copies components from the registry
into your project, so you can change them. You do not need it to use
components: they are all in `ramen::ui` already. See
[Components](Components#the-model). It is the `cli/` crate of this repository.

## Install

Each [release](https://github.com/Sn0wAlice/ramen/releases) carries ready-made
binaries, from the release after 0.1.0 on: Linux (x86_64, arm64, static), macOS
(Apple silicon, Intel) and Windows (x86_64). On Linux or macOS:

```bash
tar -xzf ramen-v0.2.0-aarch64-apple-darwin.tar.gz
sudo mv ramen /usr/local/bin/
```

Or from a checkout of the repository, with Rust installed:

```bash
cargo install --path cli
```

Either way you get a binary named `ramen`. It is not published on crates.io yet.

### Check a downloaded binary

Every binary is built by the release workflow of this repository, which signs a
record of how it was built (a [build provenance
attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations)).
Check it before running the binary:

```bash
gh attestation verify ramen-v0.2.0-aarch64-apple-darwin.tar.gz --repo Sn0wAlice/ramen
```

It fails if the file was changed after the build, or was built anywhere else
than this repository's workflow. `SHA256SUMS` in the release lists the
checksums, for tools that check those instead.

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
