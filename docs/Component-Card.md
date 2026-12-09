# Card

A bordered container with a title, an optional description, a body and an optional footer. The usual way to group related content on a page.

| | |
| --- | --- |
| Import | `use ramen::ui::{Card};` |
| Source | `registry/card.rs` |
| Customise | `ramen add card` copies it into your project. See [CLI](CLI). |
| Category | layout |

## When to use

Use it to frame a form, a list or a summary. The title is an `<h2>`.

## Usage

```rust
<Card title="Team" description="People with access.">
    <p>"3 members"</p>
</Card>
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `title` | `String` |  | Rendered as an `<h2>`. |
| `description` | `String` |  | A muted line under the title. Hidden when empty. |
| `children` | `Markup` | empty | The body. |
| `footer` | `Option<Markup>` | none | Pass `footer={html! { ... }}`. Typically buttons. |

A prop you leave out takes its default.
