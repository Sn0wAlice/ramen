# Security policy

ramen is a security library: a way to get untrusted data into a page without
it being escaped, or past the middleware's checks, is a bug we want to hear
about.

## Reporting a vulnerability

Please report privately, not in a public issue: open the repository's
**Security** tab and choose **Report a vulnerability**. The report stays
between you and the maintainers until a fix is published.

Include what you can of:

- the template or request that triggers it, as small as possible;
- what is rendered or sent, and what you expected instead;
- the ramen version, or the commit.

You will get an answer in that report. Once a fix is released, the advisory is
published with credit to you, unless you prefer otherwise.

## Supported versions

ramen is at 0.2 and has not been audited yet. Fixes go into the latest release
only.

| Version | Supported |
| --- | --- |
| 0.2.x | Yes |
| 0.1.x | No |

## In scope

Anything that breaks a guarantee written in [docs/Security.md](docs/Security.md)
or listed in the [threat model](docs/Threat-Model.md), for example:

- a `{value}` that ends up unescaped in element content or in an attribute;
- a dynamic URL with a dangerous scheme that passes the allowlist;
- markup the macro should refuse that compiles, or a `<script>` / `<style>`
  without the request nonce;
- a cross-origin, state-changing browser request the middleware lets through,
  or a response without the security headers;
- a value that adds structure (a link, a heading, markup) to the Markdown
  rendering;
- the MCP server or `ramen add` writing outside the project folder.

## Out of scope

What [docs/Security.md](docs/Security.md#what-ramen-does-not-do) lists as not
done: HTML passed through `Raw(...)`, protections you turned off (`csrf: false`,
a relaxed CSP), state changes behind `GET` routes, and authentication,
sessions or rate limiting.
