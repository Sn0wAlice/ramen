# MCP server

`ramen mcp` lets an AI coding agent work with ramen properly: find the right
component, read how to use it, learn the template rules before writing markup,
and copy a component into the project to customise it.

It is a [Model Context Protocol](https://modelcontextprotocol.io) server, part
of the [`ramen` CLI](CLI). It runs locally, talks over stdin/stdout, and needs
no network: the registry and the docs are compiled into the binary.

## Setup

Install the CLI (`cargo install --path cli`), then register the server with
your agent. The command is `ramen`, the argument is `mcp`, and it must be
started from the root of your project.

For clients that read a `.mcp.json` file at the project root (Claude Code and
others use this shape):

```json
{
  "mcpServers": {
    "ramen": { "command": "ramen", "args": ["mcp"] }
  }
}
```

Other clients have their own configuration file; the command and argument are
the same.

## Tools

| Tool | Arguments | Returns |
| --- | --- | --- |
| `list_components` | `query` (optional keyword) | One line per component: name, category, what it is for. The query matches name, category and description. |
| `get_component` | `name` | The component's documentation page (when to use, usage, props) followed by its full Rust source. |
| `get_guide` | none | The [agent guide](Agent-Guide): template syntax, what does not compile and what to write instead, components, the actix setup. |
| `add_component` | `names`, `dir` (optional), `force` (optional) | Copies the components into the project, like [`ramen add`](CLI#ramen-add), and returns the list of files written. |

The three first tools only read and are marked read-only. `add_component`
writes files, so agents normally ask for confirmation before calling it.

### What an agent is told to do

The server's instructions ask the agent to call `get_guide` before writing a
template and `get_component` before using a component. With those two calls it
knows, for example, that `onclick` does not compile and that a `Dialog` needs a
unique `id`, instead of finding out from compiler errors.

### `add_component` limits

- `dir` must stay inside the project: absolute paths and `..` are refused.
- Existing files are kept unless `force` is `true`, exactly like `ramen add`.
- An unknown name stops the call before anything is written.

## Where the content comes from

| Content | Source in the repository |
| --- | --- |
| Component list | `registry/registry.json` |
| Component documentation | `docs/Component-<Name>.md` |
| Component source | `registry/<name>.rs` |
| Guide | `docs/Agent-Guide.md` |

These are the same files as the library, the CLI and this documentation, so an
agent reads exactly what a human reads. They are embedded at build time:
rebuild the CLI to pick up changes.

## Protocol support

The server implements tools only, over the stdio transport.

It answers both generations of the protocol from the same process:

- the stateless revision `2026-07-28` (`server/discover`, version carried in
  each request);
- the earlier handshake revisions (`initialize`), from `2024-11-05` to
  `2025-11-25`.

It has been tested with a scripted client speaking both, not yet with every
agent on the market. If a client fails to connect, that is a bug worth
reporting with the client's name and version.

Not implemented: resources, prompts, the HTTP transport.
