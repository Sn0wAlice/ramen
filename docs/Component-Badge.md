# Badge

A small pill-shaped label for a status, a count or a tag, shown inline next to other content.

| | |
| --- | --- |
| Import | `use ramen::ui::{Badge, badge};` |
| Source | `registry/badge.rs` |
| Customise | `ramen add badge` copies it into your project. See [CLI](CLI). |
| Category | display |

## When to use

Use it for short, non-interactive information: "beta", "3 new", "admin". It is a `<span>`, not a button or a link.

## Usage

```rust
<Badge variant={badge::Variant::Outline}>"beta"</Badge>
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `variant` | `badge::Variant` | `Default` | `Default` (filled), `Outline` or `Destructive`. |
| `children` | `Markup` | empty | The label. |

A prop you leave out takes its default.
