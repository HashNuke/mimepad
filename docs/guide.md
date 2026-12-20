# MimePad guide

## Connect ChatGPT

1. Set up an HTTPS reverse proxy that preserves the public Host header and forwards `/mcp`, `/.well-known/*`, and `/oauth/*` to MimePad. The configured resource URL must match the one entered in ChatGPT.
2. In ChatGPT Plugins choose **+ → Add custom MCP server**, enter the public URL ending in `/mcp`, and choose OAuth with CIMD. MimePad fetches ChatGPT’s published client metadata and validates the redirect URI. It supports the public-client method `none` with authorization code and S256 PKCE. [OpenAI OAuth setup](https://developers.openai.com/plugins/build/auth)
3. On your MimePad domain, enter your owner password and choose **Notes**, **Agents**, or both before selecting **Allow access**. Start a chat, select MimePad, and ask it to list your folders. [OpenAI connection guide](https://developers.openai.com/plugins/deploy/connect-chatgpt)

For a private MCP connection, select **Tunnel** in ChatGPT and point the tunnel client at the loopback MCP listener. Keep the HTTPS origin from `oauth.resource` reachable from your browser and set the tunnel client's `mcp.oauth_trusted_origins` and `harpoon.oauth_forward_origins` to lists containing that exact origin. The first permits metadata discovery. The second registers the OAuth targets that ChatGPT accesses through the tunnel. On that public host, forward only `/oauth/authorize`, `/oauth/token`, `/oauth/revoke`, `/.well-known/oauth-authorization-server`, `/.well-known/oauth-protected-resource`, and `/.well-known/oauth-protected-resource/mcp`. Return 404 for all other paths, including `/mcp`. [OpenAI Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels)

## Configuration

On Linux and macOS the default config is `~/.config/mimepad/config.toml`, or `$XDG_CONFIG_HOME/mimepad/config.toml` when `XDG_CONFIG_HOME` is absolute. For a custom location, pass the same `--config` path to all three commands:

```sh
mimepad --config ./mimepad.toml init
mimepad --config ./mimepad.toml password
mimepad --config ./mimepad.toml
```

See the [sample configuration](../config.example.toml) for a server behind an HTTPS reverse proxy. Set `base_url` to the public origin without a path. The MCP URL is that origin plus `/mcp`. Existing configurations with only `oauth.resource` still work. If both settings are present they must agree. The `listen` address remains independent.

### Browser notebook

Visit the configured `base_url` and sign in with a local account. To make the notebook available behind a reverse proxy, forward `/`, `/assets/*`, `/fonts/*`, `/invite`, `/w/*`, `/notes/*`, `/drawings/*` and `/api/*` on that origin in addition to the MCP and OAuth paths. Preserve the request origin and use HTTPS for public access. Keep the restricted tunnel setup above separate if the notebook should remain private.

- Open the account menu and choose **Settings** to change the time zone. Search checks note titles and Markdown bodies, plus drawing titles.
- Type directly into a note or switch to source. Images pasted or selected in the editor are stored in SQLite. PNG, JPEG, WebP and GIF uploads are limited to 8 MiB each and must pass decoder size checks.
- To show a drawing in a note, use Markdown such as `![Plan](/drawings/12)`. Click its thumbnail to open the board. To link back, drag a note from the list onto the board. Document and image links require access to the workspace.
- Deleting a folder moves its documents to Trash individually. Restore each document within 30 days. Its original folder is recreated if necessary, with a suffix if the name is taken. Empty folders cannot be restored. Expired items become inaccessible even if the server was offline at the deadline. Cleanup runs at startup and hourly. Back up the entire database to include drawings and image data.

#### Workspaces and invitations

Choose the workspace name below **New** to switch workspaces or create one. Everyone has a private **Personal** workspace. Signing in at the home page opens the last workspace you used, or Personal if you no longer have access. MCP tools always use Personal.

Open **Workspace settings** to manage the workspace. Admins can change its name or URL independently. Personal has a fixed name. Changing a URL retires the old address, so share fresh links after a change. Copy an open document’s address from your browser. The recipient must already have access.

In a shared workspace, open **Members** to invite someone by username or generate a one-time link. Choose their role before sending the invitation. Share links privately. An untargeted link allows anyone holding it to join. Invitations expire after seven days. Recipients can sign in or register from the link and must explicitly accept. Existing users can also open **Invitations** from their account menu.

| Role | Access |
| --- | --- |
| Viewer | Browse, search, read and manage personal favorites |
| Editor | Viewer access plus editing, organizing, uploading, moving documents to Trash and restoring them |
| Admin | Editor access plus permanent deletion, workspace settings and membership management |

Roles apply separately in each workspace. The last Admin must appoint another Admin before leaving. Leaving removes your favorites in that workspace and keeps shared documents in place.

Lists load 50 summaries at a time. Scroll or choose **Load more** to continue. Open a row to fetch its contents. Search covers the entire workspace. Open **Trash** to search deleted documents separately.

#### Markdown tables

Live table previews require a build newer than the v1.1.0 release. Earlier builds show the Markdown source.

Type or paste a pipe table on its own lines, with a blank line before and after it. Use a colon at the right end of a divider to right-align numbers.

```markdown
| Item | Quantity |
| --- | ---: |
| Pens | 12 |
| Paper | 3 |
```

Move the caret outside the table to see the preview. Click a cell to edit its Markdown, or focus the table and press **Enter**. Wide tables scroll sideways. Use **Source** to see the entire note as Markdown.

### Drawing inserts

Choose **Insert** on a drawing and select a format. To edit a generated image, select exactly one and choose **Insert** again. The dialog opens its original source. **Update selection** keeps the element ID and width, resets any crop and adjusts the height. Pasted images and converted shapes have no source editor. A failed preview leaves the previous image intact. The source is available through `read_drawing` in the element's `customData`.

- **CSV table** preserves text including leading zeros and quoted line breaks. Use up to 90 rows and 25 columns. **CSV bar chart** takes a header and two columns of labels and non-negative numbers.
- **MathML** accepts presentation markup inside `<math>`. MathJax creates SVG locally.
- **Mermaid** creates an image. **Mermaid as shapes** converts supported flowcharts to independent elements. Moving a shape leaves the original source unchanged.
- **PlantUML** uses the [official engine](https://github.com/plantuml/plantuml/blob/master/PUBLISHING_NPM.md). Wrap the diagram in `@startuml` and `@enduml`. Sequence, class, activity and component diagrams have been tested. External includes, preprocessing directives and remote image references are disabled. Keep inputs within 500 lines and 16,000 characters.

These inserts run in your browser. The notebook saves generated images as PNGs in SQLite, with editable source in the scene. The account menu’s **Settings** also lets you switch themes for this account on this device.

### Building the browser notebook

For a source checkout, install Node.js 24 and run `npm ci --ignore-scripts` in `frontend/` before building with Cargo. Repeat after changing the lockfile. The build script bundles the UI. Before packaging, run `npm run build` in `frontend/` so that the archive includes current assets. Verify that `git status --porcelain --untracked-files=all` is empty, then run `cargo package --locked --allow-dirty` at the repository root. Cargo counts the generated files in the ignored `frontend/dist` directory as dirty. Packaged builds use those assets directly.

### Install a release

Download the archive for your machine and `SHA256SUMS` from the same [GitHub release](https://github.com/HashNuke/mimepad/releases). For example, the v1.1.0 archives are `mimepad-v1.1.0-x86_64-unknown-linux-gnu.tar.gz` for Linux x86-64 and `mimepad-v1.1.0-aarch64-apple-darwin.tar.gz` for Apple Silicon macOS. Substitute the tag you downloaded in the commands below.

In a clean download directory, run the pair of commands for your system. Stop if the checksum does not report **OK**.

```sh
# Linux x86-64
archive=mimepad-v1.1.0-x86_64-unknown-linux-gnu.tar.gz
grep -F "  $archive" SHA256SUMS | sha256sum -c -

# macOS Apple Silicon
archive=mimepad-v1.1.0-aarch64-apple-darwin.tar.gz
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
```

Extract with `tar -xzf "$archive"` and check `./mimepad --version`. For a new installation, put the executable on your PATH and follow [manual setup](../README.md#manual-setup). For an existing installation, follow the upgrade steps below before replacing anything.

### Accounts and upgrades

Builds with update notices show the running version in the account menu. For older releases, including the published v1.1.0 archives, use `mimepad --version` instead. When a newer stable release is available, **View changelog** opens that release on GitHub. The server checks GitHub in the background once a day, sending no notebook or account data. If GitHub is unreachable, the notebook keeps working and the menu uses the last successful check. Set `MIMEPAD_DISABLE_UPDATE_CHECK=1` on the service to stop future requests while keeping the cached result. All upgrades are manual.

1. Download and verify the release as described above.
2. Stop the service and back up the files described below. Keep the previous executable with the backup.
3. Replace the executable at the path used by the service. Run that exact path with `--version` and check the result against the release tag.
4. Restart the service with its existing config. Reload the notebook, sign in, verify the running version in the account menu if available and open an existing note.


Stop the old service before starting the new binary or running its account commands. Save a private backup of the config and the complete SQLite database, including any associated journal or WAL files. On first open, MimePad upgrades versions 5 through 10 to version 11 using compiled Laravel migrations. Single-user installations keep their folders, notes and grants under `owner`. Each existing account keeps its notebook in Personal. Earlier binaries cannot open the upgraded database. The built-in issuer imports the legacy Argon2id hash into SQLite and removes `oauth.owner_password_hash` from the writable config after committing. Existing passwords and grants keep working.

If cleanup fails, restore write access and retry. A conflicting legacy hash stops startup. Verify that the database and config belong together before removing the obsolete field. To roll back, stop the service and restore the matching pre-upgrade database and config together before running the old binary. Changes after that backup will be lost on rollback.

With built-in OAuth, run these commands locally as the service operator. Each prompts for a password.

```sh
mimepad password
mimepad add-user alice
mimepad password alice
```

The first command sets the owner password. The second creates a user with a private notebook. The third resets that user's password. Resetting a password revokes that user's existing grants. Start or restart the server after initial owner setup. Other users can sign in by replacing `owner` on the approval form and choosing **Notes**. Only the owner can approve **Agents**. Host agents have the service account's filesystem access, so grant this permission only to trusted clients.

External introspection retains single-owner behavior. Every accepted external token acts for the owner within its granted scopes. Local account sign-in is unavailable in this mode.

### Storage

On first startup MimePad creates the configured directory and opens or creates `mimepad.sqlite3` inside it. New installs default to `~/.mimepad/mimepad.sqlite3`. An explicit `repository_path` takes precedence. On upgrade, if the only default-location database is `~/notes/mimepad.sqlite3`, MimePad continues using it. New databases start empty using `src/schema.sql`. On restart, MimePad opens its existing database. An incompatible database causes startup to fail.

Keep the data directory private. The database contains both notes and OAuth grants. Use SQLite’s backup facility for a live backup, or stop MimePad before copying the database.

Both note timestamps start at creation. Content changes update `updated_at`.

Approval codes expire after five minutes. Access tokens last one hour. Refresh tokens rotate on use and expire after 30 days. SQLite stores only hashes of the codes and tokens. A client can revoke its grant at `/oauth/revoke`. By default any public OAuth client can request approval using its HTTPS client metadata document as its client ID. MimePad verifies that the document identifies the client and lists the requested callback. The consent screen shows the exact client ID. Each grant belongs to the client you approve. Setting `oauth.client_metadata_url` explicitly restricts the server to that one client. Remove that optional setting to accept new clients without changing the config.

### Existing external OAuth providers

Existing setups can continue delegating consent and token issuance to their provider. Add all three keys under `[oauth]`: `issuer`, `introspection_url`, and `client_id`. Set `MIMEPAD_INTROSPECTION_SECRET` in the server environment. The provider must return an active access token with the configured resource audience and at least one of the `notes` and `agents` scopes. MimePad validates these tokens by introspection on each request.

## Local coding agents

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

## Tests

Run `cargo test --locked`. The tests use disposable data directories, SQLite databases and configuration files under the repository’s gitignored `tmp/`. They exercise empty database initialization, the note and coding-agent tools, concurrent patches, external introspection, built-in OAuth consent, token rotation, revocation and restart persistence.

## Releases

Review changes on Fridays. Publish when there are user-facing changes and ship urgent fixes as needed. Use a patch bump for compatible fixes, a minor bump for compatible features and a major bump for breaking changes.

1. Run `bin/bump-version patch`, `minor`, or `major` with Python 3.11+. It updates the package in both Cargo.toml and Cargo.lock.
2. Add a dated section at the top of CHANGELOG.md, such as `## 1.1.0 - 2026-12-19`. Commit the notes and version bump, then push to main.
3. Run `bin/release` from clean main to create the annotated local tag. Push the exact tag printed by the script to start publication.

GitHub Actions runs formatting, Clippy, and tests for pull requests and main. Release tags run the same checks, build Linux x86-64 and macOS Apple Silicon binaries, and publish the archives and SHA-256 checksums in GitHub Releases. Versions 1.0.0 and 1.1.0 ship on GitHub only. For other tags, a separate job publishes the same tagged package to crates.io using the repository secret `CARGO_REGISTRY_TOKEN`. The first upload requires a crates.io token that can publish a new crate. If one destination fails, use **Re-run failed jobs** on the release workflow after fixing the issue.
