use ramen::{Markup, html};

#[derive(Clone, Copy, Default)]
pub enum Variant {
    #[default]
    Info,
    Destructive,
}

/// `<Alert title="Heads up">"Something happened."</Alert>`
#[derive(Default)]
pub struct Alert {
    pub variant: Variant,
    pub title: String,
    pub children: Markup<'static>,
}

impl Alert {
    pub fn render(self) -> Markup<'static> {
        let class = match self.variant {
            Variant::Info => "alert",
            Variant::Destructive => "alert alert-destructive",
        };
        html! {
            <div class={class} role="alert">
                <strong class="alert-title">{self.title}</strong>
                <div>{self.children}</div>
            </div>
        }
    }
}
