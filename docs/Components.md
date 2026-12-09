# Components

## The model

Components come in two steps, and you choose per component how far to go.

**1. Use the library version.** Every component is available in `ramen::ui`
(feature `ui`, on by default). Nothing to copy:

```rust
use ramen::ui::{Button, Card};
```

**2. Replace it with your own.** When a component needs a change the props do
not offer, [`ramen add`](CLI) copies its file into your project. It is then
your code, and it replaces the library version:

```bash
ramen add button
```

```rust
mod components;
use components::{Button, Card};   // Button is yours, Card still comes from ramen
```

This is the shadcn approach, applied to server-side Rust, with a shortcut for
the components you are happy with as they are.

What that means in practice:

- No theme object or override system. To change a button, edit your
  `button.rs`.
- Library components get fixes when you update ramen. A component you copied
  no longer changes until you run `ramen add --force`.
- Both versions come from the same files (`registry/`), so the copy you get is
  exactly the library version at that moment.

### How the replacement works

`ramen add` creates `src/components/mod.rs` like this:

```rust
pub use ramen::ui::*;            // every library component

pub const CSS: &str = include_str!("ramen.css");
pub mod button;
pub use button::Button;          // your Button wins over the library one
```

In Rust, an item named explicitly takes priority over one brought in by `*`.
So importing from `components` always gives the full set, with your versions
where you made one. Templates do not change: `<Button>` is whichever `Button`
is in scope.

The same holds for the stylesheet: `components::CSS` is your local
`ramen.css`, free to edit.

## What a component is

A struct with `Default`, and a `render` method that returns `Markup`:

```rust
use ramen::{Markup, html};

#[derive(Default)]
pub struct Chip {
    pub label: String,
    pub children: Markup<'static>,
}

impl Chip {
    pub fn render(self) -> Markup<'static> {
        html! { <span class="chip" title={self.label}>{self.children}</span> }
    }
}
```

There is no trait to implement and no macro to derive.

## Using a component

A tag that starts with a capital letter is a component:

```rust
html! { <Chip label="Status">"beta"</Chip> }
```

The macro turns this into plain Rust:

```rust
Chip {
    label: "Status".into(),
    children: html! { "beta" },
    ..Default::default()
}
.render()
```

So the rules are the rules of a struct literal:

| In the template | Meaning |
| --- | --- |
| `label="Status"` | Sets the field, through `.into()`. A `String` field accepts a literal. |
| `variant={Variant::Ghost}` | Any expression of the field's type. |
| `disabled` | Sets a `bool` field to `true`. |
| content between the tags | Goes to the `children` field. |
| a prop you leave out | Takes its `Default` value. |
| a prop that does not exist | Compile error, pointing at the struct. |

A component with no `children` field cannot have content; one with no props you
care about is written `<Divider />`.

Components may be referenced by path: `<ui::Button>`.

## Writing your own

1. Create a struct deriving `Default`. Use `String` for text, `bool` for flags,
   an enum with `#[default]` for variants, `Markup<'static>` for slots.
2. Add `pub fn render(self) -> Markup<'static>`.
3. Build optional parts with `Option`:

```rust
let hint = (!self.hint.is_empty()).then(|| html! { <p class="hint">{self.hint}</p> });
html! { <div>{self.children} {hint}</div> }
```

A component's markup can also live in an HTML file next to it. Its fields are
the template's variables:

```rust
pub fn render(self) -> Markup<'static> {
    html_file!("src/components/card.html")   // uses {self.title}, {self.children}
}
```

Everything a component outputs goes through the template compiler, so it gets
the same [security rules](Security) as the rest of your templates.

## Interactivity without a framework

Registry components use what the browser provides before reaching for
JavaScript: `<dialog>` for modals, invoker commands (`command` / `commandfor`)
to open them, `<form method="dialog">` to close them, `<details>` for
disclosure. This keeps them compatible with a strict CSP.

When a component does need a script, write it in a `<script>` tag (it gets the
nonce) and attach behaviour with `addEventListener`.

## Registry catalogue

Each component has its own page with usage and props. Sources are in
`registry/`, indexed by `registry/registry.json`. Styles are in
`registry/ramen.css`, built on CSS variables (`--primary`, `--border`,
`--radius`, ...) with a dark scheme.

| Component | Category | What it is |
| --- | --- | --- |
| [Alert](Component-Alert) | feedback | A callout for a message or an error. |
| [Badge](Component-Badge) | display | A small status label. |
| [Button](Component-Button) | forms | A button with five variants. |
| [Card](Component-Card) | layout | A titled container with an optional footer. |
| [Dialog](Component-Dialog) | overlay | A modal on the native `<dialog>`, no JavaScript. |
| [Field](Component-Field) | forms | A label, a control, and a hint or an error. |
| [Input](Component-Input) | forms | A single-line text input. |

### Adding a component to the registry

1. Write `registry/<name>.rs` and declare it in `registry/mod.rs`.
2. Add its styles to `registry/ramen.css`.
3. Add an entry to `registry/registry.json`.
4. Write `docs/Component-<Name>.md`.
5. Add the name to the `files!` list in `cli/src/main.rs`.

A test in the CLI fails if the index, the source and the documentation page do
not line up.
