# Dialog

A modal dialog that needs no JavaScript. Renders its own trigger button, then a native `<dialog>` that opens on click and closes with its Close button or Escape.

| | |
| --- | --- |
| Import | `use ramen::ui::{Dialog};` |
| Source | `registry/dialog.rs` |
| Customise | `ramen add dialog` copies it into your project. See [CLI](CLI). |
| Category | overlay |

## When to use

Use it for content the user must read or act on before continuing: a confirmation, details, a short form.

## Usage

```rust
<Dialog id="about" trigger="About" title="About this app">
    <p>"Built with ramen."</p>
</Dialog>
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `id` | `String` |  | Required, and unique on the page: it links the trigger to the dialog. |
| `trigger` | `String` |  | Label of the button that opens the dialog. |
| `title` | `String` |  | The heading, also the accessible name (`aria-labelledby`). |
| `children` | `Markup` | empty | The body. |

A prop you leave out takes its default.

## Notes

It opens through the invoker commands API (`command="show-modal"` and `commandfor`), which recent versions of the major browsers support. In a browser without it the trigger does nothing: check current support before relying on it for something critical, or add a small script fallback in your copy of the file.
