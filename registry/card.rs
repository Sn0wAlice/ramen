use ramen::{Markup, html};

/// `<Card title="Team" description="Who can access this">...</Card>`
#[derive(Default)]
pub struct Card {
    pub title: String,
    pub description: String,
    pub children: Markup<'static>,
    pub footer: Option<Markup<'static>>,
}

impl Card {
    pub fn render(self) -> Markup<'static> {
        let description = (!self.description.is_empty())
            .then(|| html! { <p class="card-description">{self.description}</p> });
        let footer = self
            .footer
            .map(|f| html! { <div class="card-footer">{f}</div> });
        html! {
            <section class="card">
                <header class="card-header">
                    <h2 class="card-title">{self.title}</h2>
                    {description}
                </header>
                <div class="card-content">{self.children}</div>
                {footer}
            </section>
        }
    }
}
