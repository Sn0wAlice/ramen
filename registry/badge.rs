use ramen::{Markup, html};

#[derive(Clone, Copy, Default)]
pub enum Variant {
    #[default]
    Default,
    Outline,
    Destructive,
}

/// `<Badge variant={Variant::Outline}>"beta"</Badge>`
#[derive(Default)]
pub struct Badge {
    pub variant: Variant,
    pub children: Markup<'static>,
}

impl Badge {
    pub fn render(self) -> Markup<'static> {
        let class = match self.variant {
            Variant::Default => "badge",
            Variant::Outline => "badge badge-outline",
            Variant::Destructive => "badge badge-destructive",
        };
        html! { <span class={class}>{self.children}</span> }
    }
}
