# MimePad

MimePad serves Markdown notes over Streamable HTTP at `/mcp`. SQLite assigns each note a unique integer ID and stores its title, text, and folder. Folders are flat.

## Install

To use the setup wizard described below, install from the repository with a current Rust toolchain. Cargo installs the executable in `~/.cargo/bin` by default.

```sh
cargo install --locked --git https://github.com/HashNuke/mimepad.git mimepad
mimepad --help
```

From a local checkout, use `cargo install --locked --path .`. Prebuilt archives for Linux x86-64 and macOS Apple Silicon are also available. Download your archive and `SHA256SUMS`, verify the archive’s SHA-256 digest, extract it, and install the executable with `install -m 755 mimepad ~/.local/bin/mimepad` after creating `~/.local/bin` and adding it to your PATH. The v0.2.0 binaries predate the setup wizard. [GitHub Releases](https://github.com/HashNuke/mimepad/releases)

## First-time setup

1. Run `mimepad init`. Press Enter at a prompt to accept its default. In noninteractive shells the command writes the defaults. Running it again preserves the existing file and prints its path.
2. **Projects directory.** Choose the directory containing the checkouts your coding agents work on. The default is `~/projects`. For example, `project: "vxpipe"` selects the existing checkout at `~/projects/vxpipe`.
3. **Data directory.** Choose where MimePad should store `mimepad.sqlite3`, which holds notes and OAuth grants. The default for new installs is `~/.mimepad`. The server creates this directory on first startup.
4. **MCP URL.** Accept `http://127.0.0.1:8467/mcp` for local use. For a remote client, enter the HTTPS address it will connect to, such as `https://notes.example.com/mcp`. The server listens on `127.0.0.1:8467` by default. Forward the public endpoint to that listener as described under **Connect ChatGPT**.
5. Run `mimepad password` and enter an owner password twice. MimePad stores its hash under `[oauth]`. Use this password when approving a client.
6. Run `mimepad` to start the server. Edit the config file printed by `init` to change any setting, then restart MimePad.

On Linux and macOS the default config is `~/.config/mimepad/config.toml`, or `$XDG_CONFIG_HOME/mimepad/config.toml` when `XDG_CONFIG_HOME` is absolute. For a custom location, pass the same `--config` path to all three commands:

```sh
mimepad --config ./mimepad.toml init
mimepad --config ./mimepad.toml password
mimepad --config ./mimepad.toml
```

With a v0.2.0 release binary, create the config file by hand before running `mimepad password`. Substitute your own absolute paths and MCP URL.

```toml
projects_dir = "/home/alex/projects"
repository_path = "/home/alex/.mimepad"
listen = "127.0.0.1:8467"

[oauth]
resource = "http://127.0.0.1:8467/mcp"
```

### Storage

On first startup MimePad creates the configured directory and opens or creates `mimepad.sqlite3` inside it. New installs default to `~/.mimepad/mimepad.sqlite3`. An explicit `repository_path` takes precedence. On upgrade, if the only default-location database is `~/notes/mimepad.sqlite3`, MimePad continues using it. New databases start empty using `src/schema.sql`. On restart, MimePad opens its existing database. An incompatible database causes startup to fail.

Keep the data directory private. The database contains both notes and OAuth grants. Use SQLite’s backup facility for a live backup, or stop MimePad before copying the database.

Both note timestamps start at creation. Content changes update `updated_at`.

### Connect ChatGPT

1. Set up an HTTPS reverse proxy that preserves the public Host header and forwards `/mcp`, `/.well-known/*`, and `/oauth/*` to MimePad. The configured resource URL must match the one entered in ChatGPT.
2. In ChatGPT Plugins choose **+ → Add custom MCP server**, enter the public URL ending in `/mcp`, and choose OAuth with CIMD. MimePad fetches ChatGPT’s published client metadata and validates the redirect URI. It supports the public-client method `none` with authorization code and S256 PKCE. [OpenAI OAuth setup](https://developers.openai.com/plugins/build/auth)
3. On your MimePad domain, enter your owner password and select **Allow access** to grant read and write access to this instance. Start a chat, select MimePad, and ask it to list your folders. [OpenAI connection guide](https://developers.openai.com/plugins/deploy/connect-chatgpt)

For a private MCP connection, select **Tunnel** in ChatGPT and point the tunnel client at the loopback MCP listener. Keep the HTTPS origin from `oauth.resource` reachable from your browser and set the tunnel client's `mcp.oauth_trusted_origins` and `harpoon.oauth_forward_origins` to lists containing that exact origin. The first permits metadata discovery. The second registers the OAuth targets that ChatGPT accesses through the tunnel. On that public host, forward only `/oauth/authorize`, `/oauth/token`, `/oauth/revoke`, `/.well-known/oauth-authorization-server`, `/.well-known/oauth-protected-resource`, and `/.well-known/oauth-protected-resource/mcp`. Return 404 for all other paths, including `/mcp`. [OpenAI Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels)

Approval codes expire after five minutes. Access tokens last one hour. Refresh tokens rotate on use and expire after 30 days. SQLite stores only hashes of the codes and tokens. A client can revoke its grant at `/oauth/revoke`. By default any public OAuth client can request approval using its HTTPS client metadata document as its client ID. MimePad verifies that the document identifies the client and lists the requested callback. The consent screen shows the exact client ID. Each grant belongs to the client you approve. Setting `oauth.client_metadata_url` explicitly restricts the server to that one client. Remove that optional setting to accept new clients without changing the config.

### Existing external OAuth providers

Existing setups can continue delegating consent and token issuance to their provider. Add all three keys under `[oauth]`: `issuer`, `introspection_url`, and `client_id`. Set `MIMEPAD_INTROSPECTION_SECRET` in the server environment. The provider must return an active access token with the configured resource audience and at least one of the `notes` and `agents` scopes. MimePad validates these tokens by introspection on each request.

## Tools

| Tool | Arguments and behavior |
| --- | --- |
| `create_folder` | Supply `folder` to create an empty top-level folder. Returns `{"folder":"work"}` for a new folder named `work`, or `already_exists` for a duplicate. |
| `list_folders` | List folder names in sorted order. |
| `search_folders` | `folderPrefix` filters names by a case-sensitive prefix. |
| `create_note` | Supply `content`, an optional `title` (defaults to `Untitled`), and an optional `folder` (defaults to `general`). Creates the folder if needed and returns the numeric `note_id` and folder. Duplicate titles are allowed. |
| `grep_notes` | Supply `args` as rg-style tokens and optionally `folder`. Use regex, `-F`, `-i`, title globs with `-g`, and context with `-A`, `-B`, or `-C`. Optional numeric IDs after the pattern restrict the search. Every title, content, and context row includes the note’s `note_id`, title, and folder. Content rows have their original line number and text. A title hit has `kind: "title"` and a null line number. Default context is one line on either side. |
| `read_note` | Supply `note_id` and optionally a positive 1-based `offset` and positive `limit`. Each source line, including blank lines, starts with its unpadded decimal line number and one literal tab, as in Claude Code’s default text Read output. For example, the JSON string `"10\t    return value\n"` preserves the four spaces in the note. Long lines stay intact for the viewer to wrap. Reads include the title, folder, and creation and update timestamps. |
| `edit_note` | Supply `note_id` and a Codex-style `patch` with the hunks between Begin Patch and End Patch. Use the original line text after the display tab as patch context. All hunks apply together. Missing or ambiguous context identifies the failed hunk. |

For example, search with `{"folder":"work","args":["-iF","draft the agenda"]}`. If the result has `"note_id":17` and line number 42, read three lines with `{"note_id":17,"offset":41,"limit":3}`. To mark the task done, pass the same ID to `edit_note` with this patch:

```diff
*** Begin Patch
@@
-- Draft the agenda
+- [x] Draft the agenda
*** End Patch
```

## Coding-agent threads

MimePad can delegate work to an existing local Codex App Server or OpenCode v2 service. On the built-in consent page, select **Agents** to use thread tools, **Notes** to use note and folder tools, or both. At least one permission is required. The initial bearer challenge requests `notes agents`. The owner can select either or both permissions even when the client requests only Notes. The token response reports the approved scopes. Refreshing a token preserves the approved permissions.

For Codex, run MimePad as a user with access to the daemon’s Unix socket. It defaults to `$CODEX_HOME/app-server-control/app-server-control.sock`, using `$HOME/.codex` when `CODEX_HOME` is unset. Override the socket path in the MimePad config if needed. Existing threads retain their Codex workspace.

```toml
[codex]
socket = "/absolute/path/to/app-server-control.sock"
```

For project selection, put `projects_dir` at the **top level** of the MimePad TOML, before any table headers. Supply an existing directory path relative to it, such as `my-app` or `vxpipe-repos/vxpipe`. With the following config, `project: "vxpipe-repos/vxpipe"` selects `/home/malt/projects/vxpipe-repos/vxpipe`. Both agents require a project for creation. Reading history requires the project path to match the thread’s saved working directory. Follow-ups use the saved directory automatically.

```toml
projects_dir = "/home/malt/projects"
```

OpenCode uses its running local v2 service. MimePad reads the service address and credentials from `$XDG_STATE_HOME/opencode/service.json` (default `$HOME/.local/state/opencode/service.json`). To use a different service file, set `service_file` under `[opencode]`. Run `opencode service status` as the service user to check availability.

| MCP tool | Arguments and result |
| --- | --- |
| `list_threads` | Pass `agent` and optionally `project` to filter by working directory. For subsequent pages pass `cursor` with the same filter. Returns thread summaries, including conversations started outside MimePad, and `next_cursor` for the next page. |
| `read_thread` | Pass `agent`, `thread_id`, and `project`. Returns status and chronological turns with their items, including user messages and agent replies. |
| `create_thread` | Pass `agent`, a nonblank `message`, `project`, and optionally `model` and `reasoning_effort`. For example, `"reasoning_effort":"high"` selects a supported Codex reasoning level or OpenCode model variant. Omit it for the backend default. Starts the first turn and returns `thread_id`, `turn_id`, status, and model on acceptance. Omitting `model` uses the daemon’s configured default. |
| `send_to_thread` | Pass `agent`, `thread_id`, a nonblank `message`, and optionally `model` and `reasoning_effort`. Supply either or both to change settings for the next turn. An effort-only follow-up uses the thread’s current model. Starts a follow-up turn with the existing context. A model change persists for subsequent turns, including after reconnecting. |

Use `"agent":"codex"` or `"agent":"opencode"` on every call. For example, send `{"agent":"opencode","project":"my-app","message":"Summarize this repository’s tests.","model":"opencode-go/minimax-m4"}` to `create_thread`. The bare name `minimax-m4` selects the same OpenCode Go model. An explicit `provider/model-name` selects that provider. Omitting `model` uses OpenCode’s default on creation or the session’s current model on a follow-up. [OpenCode Go model names](https://opencode.ai/docs/console/go/)

Both backends acknowledge submission before generation finishes. Pass the returned `thread_id`, `agent`, and the matching project path to `read_thread` to check the outcome. The backend stores the thread and its history. Unsupported agents, unavailable models, unknown IDs, and connection failures produce tool errors. On an active thread, `send_to_thread` steers by default. Pass `"queue":true` to deliver the message after current work finishes. Codex returns the active `turn_id` for steering and a `queue_id` for native queue admission. OpenCode returns its accepted message ID. Omit model and effort changes on active threads. Codex falls back to a full history read when its store cannot page live turns. Both integrations use the backend’s configured permissions.

## Test

Run `cargo test --locked`. The tests use disposable data directories, SQLite databases and configuration files under the repository’s gitignored `tmp/`. They exercise empty database initialization, the note and coding-agent tools, concurrent patches, external introspection, built-in OAuth consent, token rotation, revocation and restart persistence.

## Releases

Review changes on Fridays. Publish when there are user-facing changes and ship urgent fixes as needed. While MimePad is at 0.x, use a patch bump for compatible fixes and a minor bump for new tools or breaking changes. Reserve 1.0.0 for a stable public tool and configuration contract.

1. Run `bin/bump-version patch`, `minor`, or `major` with Python 3.11+. It updates the package in both Cargo.toml and Cargo.lock.
2. Add a dated section at the top of CHANGELOG.md, such as `## 0.2.0 - 2026-12-08`. Commit the notes and version bump, then push to main.
3. Run `bin/release` from clean main to create the annotated local tag. Push the exact tag printed by the script to start publication.

GitHub Actions runs formatting, Clippy, and tests for pull requests and main. Release tags run the same checks, build Linux x86-64 and macOS Apple Silicon binaries, and publish the archives and SHA-256 checksums in GitHub Releases. A separate job publishes the same tagged package to crates.io using the repository secret `CARGO_REGISTRY_TOKEN`. The first upload requires a crates.io token that can publish a new crate. If one destination fails, use **Re-run failed jobs** on the release workflow after fixing the issue.

## License

MimePad is licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.
