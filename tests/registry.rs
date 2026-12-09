//! The registry components compile and render what they claim.

use ramen::{Ctx, html};

use ramen::ui::{Button, Card, Dialog, Field, Input, button};

#[test]
fn components_render() {
    let evil = "<script>x</script>";
    let out = html! {
        <Card title={evil} footer={html! { <Button variant={button::Variant::Ghost} disabled>"Cancel"</Button> }}>
            <Field label="Email" id="email" error="Required.">
                <Input name="email" kind="email" required invalid />
            </Field>
            <Dialog id="d" trigger="Open" title="Hi">"body"</Dialog>
        </Card>
    }
    .render(&Ctx::default());

    assert!(!out.contains(evil), "{out}");
    assert!(
        out.contains(r#"<button type="button" class="btn btn-ghost" disabled>Cancel</button>"#),
        "{out}"
    );
    assert!(
        out.contains(r#"<label class="label" for="email">Email</label>"#),
        "{out}"
    );
    assert!(
        out.contains(r#"type="email" id="email" name="email""#),
        "{out}"
    );
    assert!(out.contains(r#"required aria-invalid="true""#), "{out}");
    assert!(
        out.contains(r#"<p class="field-error" role="alert">Required.</p>"#),
        "{out}"
    );
    assert!(
        out.contains(r#"command="show-modal" commandfor="d""#),
        "{out}"
    );
    assert!(
        out.contains(r#"<dialog class="dialog" id="d" aria-labelledby="d-title">"#),
        "{out}"
    );
}
