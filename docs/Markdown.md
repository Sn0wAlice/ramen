# Markdown for AI agents

Every ramen page has a second rendering: Markdown. A client that sends
`Accept: text/markdown` gets the same page, from the same handler and the same
template, as plain Markdown instead of HTML.

It is meant for AI agents: they read the content without tags, classes, styles
and scripts, and they can submit a form without clicking through the page. On
the demo guestbook the page is about 4000 bytes of HTML and 800 bytes of
Markdown.

```bash
curl -H "Accept: text/markdown" http://127.0.0.1:8080/
```

Nothing to write: any handler that returns `Markup` does it.

## How it works

`html!` and `html_file!` know the structure of a template at compile time, so
they emit both renderings of every static piece. At request time the page is
rendered once, in the format the client asked for. No HTML is parsed or
converted at runtime.

The response has `Content-Type: text/markdown; charset=utf-8`. Both renderings
carry `Vary: Accept`, so a cache never serves one for the other. Browsers never
ask for `text/markdown`, so they are not affected.

## What becomes what

| HTML | Markdown |
| --- | --- |
| `<h1>` to `<h6>` | `#` to `######` |
| `<p>`, `<div>`, `<section>`, `<form>`, `<label>`, ... | a paragraph |
| `<a href>` | `[text](url)` |
| `<img src alt>` | `![alt](src)` |
| `<strong>`, `<b>` / `<em>`, `<i>` | `**bold**` / `*italic*` |
| `<ul>`, `<ol>`, `<li>` | lists, nested lists included |
| `<blockquote>` | `>` |
| `<code>` / `<pre>` | a code span / a fenced block |
| `<table>` | a table, first row as header |
| `<br>` / `<hr>` | a line break / `---` |
| other elements (`<span>`, `<small>`, ...) | their text |

Left out, content included: `<head>`, `<script>`, `<style>`, `<svg>`,
`<template>`, `<iframe>`, media elements, and buttons that are not in a form.
Attributes that carry no content (`class`, `id`, ...) are dropped.

## Forms are actions

An agent that drives a browser needs many steps to fill a form: look at the
page, click a field, type, look again. A form is already a description of an
HTTP request, so the Markdown rendering states it, and the agent sends the
request itself.

```html
<form method="post" action="/">
  <label>Name</label>     <input name="name" required>
  <label>Website</label>  <input name="website" type="url">
  <label>Message</label>  <textarea name="message" required></textarea>
  <button>Sign</button>
</form>
```

```markdown
Action: **Sign** `POST /`

Name

- name (text, required)

Website

- website (url)

Message

- message (text, multiple lines, required)
```

- The action is named after the submit button.
- Each control with a `name` is one line: its name, its type, `required`, and
  its current value (hidden fields included, passwords never). A `<select>`
  lists its options.
- Labels, hints and error messages stay as text around the fields.
- Fields are sent the way a browser sends them (`application/x-www-form-urlencoded`).
- An agent may leave optional fields out, where a browser sends them empty.
  Make them optional on the server too: `#[serde(default)]` on the form struct.

Two requests are enough to sign the demo guestbook:

```bash
curl -H "Accept: text/markdown" http://127.0.0.1:8080/
```

```bash
curl -d "name=Agent" -d "message=Hello" http://127.0.0.1:8080/
```

This works with components too: `Field`, `Input` and `Button` are made of the
same elements.

### Actions that need a person

Mark a form whose effect should not be decided by an agent alone:

```html
<form method="post" action="/account/delete"
      data-agent-confirm="This deletes the account and its data.">
```

```markdown
Action: **Delete** `POST /account/delete`

Ask a person before submitting: This deletes the account and its data.
```

The attribute name is the one [UI SDK](https://ui-sdk.dev) uses. It is an
instruction to the agent, not a protection: the server cannot tell an agent
from a person. Anything that must not happen still needs authentication and
authorisation on the server.

Components need nothing special: they are built with `html!`, so a `Card`
reads as a heading and its content.

## Security

The Markdown rendering follows the same rules as the HTML one:

- Values are escaped for Markdown: a value cannot start a link, a heading, a
  list, emphasis, a table cell or an HTML tag. Control characters are removed.
- Dynamic URLs go through the same [allowlist](Security); `javascript:` becomes
  `#` here too, and a URL cannot close its link early.
- It exposes nothing more than the HTML page: same routes, same handlers, same
  authentication.
- `Raw(...)` is written as-is, as in HTML.

## Turning it off

```rust
App::new().app_data(web::Data::new(Security { markdown: false, ..Default::default() }))
```

## Rendering by hand

```rust
let text = page.render(&ramen::Ctx { markdown: true, ..Default::default() });
```

## Limits

- The result is as good as the HTML is semantic. A page made of `<div>` only
  reads as flat paragraphs.
- Forms: `<input form="...">` outside its form, `formaction` on a button, a
  button's own `name`/`value`, file uploads and `pattern`/`min`/`max` are not
  described.
- Static text right after a `{value}` may carry a spare backslash (`\-`), which
  Markdown readers ignore.
- Content negotiation is a simple test for `text/markdown` in `Accept`; q-values
  are not ranked against `text/html`.
- A value that contains line breaks keeps them.
