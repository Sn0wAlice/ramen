use ramen::{Markup, html};

/// A label, a control, and an optional hint or error.
///
/// `<Field label="Email" id="email" error={msg}><Input name="email" /></Field>`
#[derive(Default)]
pub struct Field {
    pub label: String,
    /// `id` of the control the label points to.
    pub id: String,
    pub hint: String,
    pub error: String,
    pub children: Markup<'static>,
}

impl Field {
    pub fn render(self) -> Markup<'static> {
        let hint = (!self.hint.is_empty()).then(|| html! { <p class="field-hint">{self.hint}</p> });
        let error = (!self.error.is_empty())
            .then(|| html! { <p class="field-error" role="alert">{self.error}</p> });
        html! {
            <div class="field">
                <label class="label" for={self.id}>{self.label}</label>
                {self.children}
                {hint}
                {error}
            </div>
        }
    }
}
