use ramen::{Markup, html};

/// A modal with no JavaScript: the native `<dialog>` opened by an invoker command
/// (`command="show-modal"`), closed by a `method="dialog"` form or Escape.
///
/// `<Dialog id="about" trigger="About" title="About this app">...</Dialog>`
#[derive(Default)]
pub struct Dialog {
    /// Unique on the page.
    pub id: String,
    /// Label of the button that opens the dialog.
    pub trigger: String,
    pub title: String,
    pub children: Markup<'static>,
}

impl Dialog {
    pub fn render(self) -> Markup<'static> {
        let title_id = format!("{}-title", self.id);
        html! {
            <button type="button" class="btn btn-outline" command="show-modal" commandfor={self.id.clone()}>
                {self.trigger}
            </button>
            <dialog class="dialog" id={self.id} aria-labelledby={title_id.clone()}>
                <h2 class="dialog-title" id={title_id}>{self.title}</h2>
                <div class="dialog-content">{self.children}</div>
                <form method="dialog" class="dialog-footer">
                    <button class="btn btn-secondary">"Close"</button>
                </form>
            </dialog>
        }
    }
}
