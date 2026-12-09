# Alert

A callout that tells the user something happened: a form was not saved, an action succeeded, a warning applies. Rendered with role="alert" so screen readers announce it.

| | |
| --- | --- |
| Import | `use ramen::ui::{Alert, alert};` |
| Source | `registry/alert.rs` |
| Customise | `ramen add alert` copies it into your project. See [CLI](CLI). |
| Category | feedback |

## When to use

Use it for a message tied to the page or a form as a whole. For an error on one input, use the `error` prop of [Field](Component-Field) instead.

## Usage

```rust
<Alert variant={alert::Variant::Destructive} title="Not saved">"Name is required."</Alert>
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `variant` | `alert::Variant` | `Info` | `Info` or `Destructive` (red border and text). |
| `title` | `String` |  | The bold first line. |
| `children` | `Markup` | empty | The message. |

A prop you leave out takes its default.
