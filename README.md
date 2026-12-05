# Mimepad

Mimepad serves Markdown notes over Streamable HTTP at `/mcp`. SQLite stores each note’s text, folder, and logical path. Folders are flat. A note path such as `ideas/one.md` is an identifier within a single folder.

## Run with built-in OAuth

Create `$XDG_CONFIG_HOME/mimepad/config.toml` or use the default `~/.config/mimepad/config.toml` on Linux and macOS. Put your public HTTPS URL in the OAuth section.

```toml
repository_path = "/absolute/path/to/mimepad-data"
listen = "127.0.0.1:8080"

[oauth]
resource = "https://notes.example.com/mcp"
```

Run `mimepad password` (from source, `cargo run --locked -- password`). Enter a strong owner password twice at the hidden prompts and paste the printed `owner_password_hash = "..."` line under `[oauth]` in this same config file. Enter the original password on Mimepad’s approval page. Restart Mimepad after replacing the hash.

Start the server with `cargo run --locked`. For a system-wide config, run `mimepad --config /etc/mimepad/config.toml`. Existing installations can continue using `MIMEPAD_OWNER_SECRET` when the hash entry is absent.

### Storage and upgrading

On first startup Mimepad creates the configured directory and opens or creates `mimepad.sqlite3` inside it. The default directory is `$HOME/notes`. A new database imports visible top-level directories as folders and eligible UTF-8 files within them as notes. Import skips hidden paths, symlinks, binary files and ignored files. Files at the root have no folder and are skipped. The schema and import commit in one transaction. Restarts reuse the database. Existing source files are preserved, and all subsequent note edits go to SQLite.

Keep the data directory private. The database contains both notes and OAuth grants. Use SQLite’s backup facility for a live backup, or stop Mimepad before copying the database.

Schema version 3 tracks creation and content edits inside Mimepad. Both timestamps start at creation or first import. For existing version 1 notes, both start at migration time because the original dates were never recorded.

### Connect ChatGPT

1. Set up an HTTPS reverse proxy that preserves the public Host header and forwards `/mcp`, `/.well-known/*`, and `/oauth/*` to Mimepad. The configured resource URL must match the one entered in ChatGPT.
2. In ChatGPT Plugins choose **+ → Add custom MCP server**, enter the public URL ending in `/mcp`, and choose OAuth with CIMD. Mimepad fetches ChatGPT’s published client metadata and validates the redirect URI. It supports the public-client method `none` with authorization code and S256 PKCE. [OpenAI OAuth setup](https://developers.openai.com/plugins/build/auth)
3. On your Mimepad domain, enter your owner password and select **Allow access** to grant read and write access to this instance. Start a chat, select Mimepad, and ask it to list your folders. [OpenAI connection guide](https://developers.openai.com/plugins/deploy/connect-chatgpt)

Approval codes expire after five minutes. Access tokens last one hour. Refresh tokens rotate on use and expire after 30 days. SQLite stores only hashes of the codes and tokens. A client can revoke its grant at `/oauth/revoke`. To replace ChatGPT with another trusted public client, set `oauth.client_metadata_url` to its exact HTTPS client metadata URL.

### Existing external OAuth providers

Existing setups can continue delegating consent and token issuance to their provider. Add all three keys under `[oauth]`: `issuer`, `introspection_url`, and `client_id`. Set `MIMEPAD_INTROSPECTION_SECRET` in the server environment. The provider must return an active access token with the configured resource audience and the `notes` scope. Mimepad validates these tokens by introspection on each request.

## Tools

| Tool | Arguments and behavior |
| --- | --- |
| `create_folder` | Supply `folder` to create an empty top-level folder. Returns `{"folder":"work"}` for a new folder named `work`, or `already_exists` for a duplicate. |
| `list_folders` | List folder names in sorted order. |
| `search_folders` | `folderPrefix` filters names by a case-sensitive prefix. |
| `create_note` | Supply `notePath`, `content`, and optionally `folder` (defaults to `general`). Creates the folder if needed and returns the resolved identifiers. An existing path returns `already_exists`. |
| `grep_notes` | Supply `args` as an array of rg-style tokens and optionally `folder`. Supports regex, `-F`, `-i`, `-g`, `-A`, `-B`, `-C`, and relative paths. Results distinguish matches from context and include folder, note path, line number, and text. Default context is one line on either side. |
| `read_note` | Supply `folder`, `notePath`, and optionally a positive 1-based `offset` and positive `limit`. Each returned line starts with its original number and one tab. Omitting both reads the entire note. Every read includes `createdAt` and `updatedAt` as Unix timestamps in milliseconds. |
| `edit_note` | Supply `folder` and a Codex-style `patch` updating one existing file. Use the original line text after the display tab as patch context. All hunks apply together. Missing or ambiguous context identifies the failed hunk. |

For example, search with `{"folder":"work","args":["-iF","-g","*.md","draft the agenda"]}`. If the hit is line 42 in `meetings.md`, read three lines with `{"folder":"work","notePath":"meetings.md","offset":41,"limit":3}`. To mark the task done, pass `work` as the folder and this text as the patch:

```diff
*** Begin Patch
*** Update File: meetings.md
@@
-- Draft the agenda
+- [x] Draft the agenda
*** End Patch
```

## Test

Run `cargo test --locked`. The tests use disposable data directories, SQLite databases and configuration files under the repository’s gitignored `tmp/`. They exercise legacy import, all seven tools, concurrent patches, external introspection, built-in OAuth consent, token rotation, revocation and restart persistence.
