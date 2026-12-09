# Input

A single-line text input, for text, email, URL, password and the other HTML input types.

| | |
| --- | --- |
| Import | `use ramen::ui::{Input};` |
| Source | `registry/input.rs` |
| Customise | `ramen add input` copies it into your project. See [CLI](CLI). |
| Category | forms |

## When to use

Use it inside a [Field](Component-Field), which provides the label. For multi-line text, write a `<textarea class="input">`: it takes the same style.

## Usage

```rust
<Input name="email" kind="email" placeholder="you@example.com" required />
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `name` | `String` |  | The form field name. |
| `id` | `String` | same as `name` | Matches the `id` prop of the surrounding Field by default. |
| `kind` | `String` | `"text"` | The HTML `type`: `"email"`, `"url"`, `"password"`, `"number"`, ... |
| `value` | `String` |  | The current value. Escaped like any attribute, so it is safe to pass user input back. |
| `placeholder` | `String` |  |  |
| `required` | `bool` | `false` |  |
| `invalid` | `bool` | `false` | Sets `aria-invalid="true"` and a red border. |

A prop you leave out takes its default.
