# Button

A clickable button with five visual variants. Submits a form, or is wired to behaviour by a script.

| | |
| --- | --- |
| Import | `use ramen::ui::{Button, button};` |
| Source | `registry/button.rs` |
| Customise | `ramen add button` copies it into your project. See [CLI](CLI). |
| Category | forms |

## When to use

Use it for actions. For navigation, use a plain `<a>` link. To open a modal, use [Dialog](Component-Dialog), which renders its own trigger button.

## Usage

```rust
<Button kind="submit">"Save"</Button>
<Button variant={button::Variant::Destructive}>"Delete"</Button>
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `variant` | `button::Variant` | `Primary` | `Primary`, `Secondary`, `Outline`, `Ghost` or `Destructive`. |
| `kind` | `&'static str` | `"button"` | The HTML `type`: `"button"`, `"submit"` or `"reset"`. Set `"submit"` inside a form. |
| `disabled` | `bool` | `false` |  |
| `children` | `Markup` | empty | The label. |

A prop you leave out takes its default.

## Notes

There is no `onclick` prop: inline event handlers do not compile in ramen. Give the button an `id` in your own copy, or wrap it, and attach behaviour with `addEventListener` in a `<script>`.
