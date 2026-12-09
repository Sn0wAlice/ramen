# Roadmap

What exists today is on the [home page](Home). This page lists what is planned
and not built. Nothing here works yet.

## A remote registry

[`ramen add`](CLI) exists, with the registry compiled into the binary. Planned:
a public index of components (name, files, dependencies, description) that the
CLI fetches, so components can be updated without rebuilding the CLI and teams
can host their own registry for internal components. Dependencies between
components (adding one pulls in the ones it uses) come with it.

## AI agents

The [MCP server](MCP) and the [Markdown rendering](Markdown) exist. Planned:

- Field constraints (`pattern`, `min`, `max`, `maxlength`) in the Markdown rendering of forms.
- WebMCP: registering forms as tools for agents that run inside a browser.

- An `llms.txt` index of this documentation.
- Example pages (a login form, a settings page) an agent can start from.
- Resources and prompts in the MCP server, if agents make use of them.

## Template engine

- `if` / `for` syntax in templates, instead of building `Option` and `Vec`
  values beforehand.
- Hot reload of `.html` files in development, without recompiling.
- Line numbers in errors that come from an `.html` file.
- An opt-in for `data:` image URLs.
- A typed way to pass JSON data to a script.
- Streaming rendering for large pages.

## Security

- Trusted Types and `require-trusted-types-for` in the default policy.
- Subresource Integrity for scripts and styles served by the application.
- Security headers on error responses.
- CSP report collection.

## More components

Select, checkbox, switch, tabs, dropdown menu, toast, table, tooltip.

## Other frameworks

The core has no dependency on actix. An axum layer would be a sibling of
`src/actix.rs`.
