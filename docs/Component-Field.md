# Field

One row of a form: a label, the control you put inside it, and an optional hint or error message under it.

| | |
| --- | --- |
| Import | `use ramen::ui::{Field};` |
| Source | `registry/field.rs` |
| Customise | `ramen add field` copies it into your project. See [CLI](CLI). |
| Category | forms |

## When to use

Wrap every form control in a Field so it has a label. Pass the validation message for that control in `error`.

## Usage

```rust
<Field label="Email" id="email" error={email_error}>
    <Input name="email" kind="email" />
</Field>
```

In an `.html` template, write text without the quotes.

## Props

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `label` | `String` |  | The label text. |
| `id` | `String` |  | The `id` of the control inside, so the label points to it. |
| `hint` | `String` |  | Help text. Hidden when empty. |
| `error` | `String` |  | Error text, shown in red with `role="alert"`. Hidden when empty. |
| `children` | `Markup` | empty | The control: an [Input](Component-Input), a `<textarea>`, a `<select>`. |

A prop you leave out takes its default.
