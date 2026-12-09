use ramen::{Markup, html};

/// `<Input name="email" kind="email" placeholder="you@example.com" required />`
#[derive(Default)]
pub struct Input {
    pub name: String,
    /// Defaults to `name`, so a `<Field id=...>` label finds it.
    pub id: String,
    /// The HTML `type`; "text" when empty.
    pub kind: String,
    pub value: String,
    pub placeholder: String,
    pub required: bool,
    pub invalid: bool,
}

impl Input {
    pub fn render(self) -> Markup<'static> {
        let id = if self.id.is_empty() {
            self.name.clone()
        } else {
            self.id
        };
        let kind = if self.kind.is_empty() {
            "text".into()
        } else {
            self.kind
        };
        html! {
            <input class="input" type={kind} id={id} name={self.name} value={self.value}
                placeholder={self.placeholder} required={self.required}
                aria-invalid={self.invalid.then_some("true")}>
        }
    }
}
