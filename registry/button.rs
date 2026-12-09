use ramen::{Markup, html};

#[derive(Clone, Copy, Default)]
pub enum Variant {
    #[default]
    Primary,
    Secondary,
    Outline,
    Ghost,
    Destructive,
}

/// `<Button variant={Variant::Outline} kind="submit">"Save"</Button>`
#[derive(Default)]
pub struct Button {
    pub variant: Variant,
    /// The HTML `type`: "button" (default), "submit" or "reset".
    pub kind: &'static str,
    pub disabled: bool,
    pub children: Markup<'static>,
}

impl Button {
    pub fn render(self) -> Markup<'static> {
        let class = match self.variant {
            Variant::Primary => "btn btn-primary",
            Variant::Secondary => "btn btn-secondary",
            Variant::Outline => "btn btn-outline",
            Variant::Ghost => "btn btn-ghost",
            Variant::Destructive => "btn btn-destructive",
        };
        let kind = if self.kind.is_empty() {
            "button"
        } else {
            self.kind
        };
        html! { <button type={kind} class={class} disabled={self.disabled}>{self.children}</button> }
    }
}
