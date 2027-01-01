# MimePad guide

## Connect ChatGPT

1. Set up an HTTPS reverse proxy that preserves the public Host header and forwards `/mcp`, `/.well-known/*`, and `/oauth/*` to MimePad. The configured resource URL must match the one entered in ChatGPT.
2. In ChatGPT Plugins choose **+ → Add custom MCP server**, enter the public URL ending in `/mcp`, and choose OAuth with CIMD. MimePad fetches ChatGPT’s published client metadata and validates the redirect URI. It supports the public-client method `none` with authorization code and S256 PKCE. [OpenAI OAuth setup](https://developers.openai.com/plugins/build/auth)
3. On your MimePad domain, sign in with your MimePad account, choose the workspaces and folders to share and select **Allow access**. Start a chat, select MimePad, and ask it to list your folders. [OpenAI connection guide](https://developers.openai.com/plugins/deploy/connect-chatgpt)

For a private MCP connection, select **Tunnel** in ChatGPT and point the tunnel client at the loopback MCP listener. Keep the HTTPS origin from `oauth.resource` reachable from your browser and set the tunnel client's `mcp.oauth_trusted_origins` and `harpoon.oauth_forward_origins` to lists containing that exact origin. The first permits metadata discovery. The second registers the OAuth targets that ChatGPT accesses through the tunnel. On that public host, forward only `/oauth/authorize`, `/oauth/token`, `/oauth/revoke`, `/.well-known/oauth-authorization-server`, `/.well-known/oauth-protected-resource`, and `/.well-known/oauth-protected-resource/mcp`. Return 404 for all other paths, including `/mcp`. [OpenAI Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels)

## Connect a coding client

Open **Settings → MCP** and choose your client to copy commands with your server URL. Replace the example URL below with the one from Settings.

| Client | Setup |
| --- | --- |
| [Codex](https://developers.openai.com/codex/mcp/) | Run `codex mcp add mimepad --url https://notes.example.com/mcp`. If the browser does not open, run `codex mcp login mimepad --scopes notes`. |
| [Claude Code](https://code.claude.com/docs/en/mcp) | Run `claude mcp add --transport http mimepad https://notes.example.com/mcp`. In Claude Code, enter `/mcp`, choose **mimepad**, then **Authenticate**. |
| [OpenCode CLI](https://opencode.ai/docs/mcp-servers/) | Run `opencode mcp add mimepad --url https://notes.example.com/mcp`, then `opencode mcp auth mimepad`. |

Check the requesting client and the MimePad address in your browser. The info icon shows the client ID and server URL. Sign in with your MimePad credentials. Choose **Selected workspaces** to share individual folders or all current and future folders in each selected workspace. **All current and future workspaces** also includes every folder in workspaces you join later. Choose **Allow access**, then ask the client to list your workspaces and the folders of one approved workspace.

Choosing an individual folder shares only that folder. Select each subfolder separately to include it. MCP tools use the flat keys returned by `list_folders`. Refresh the list after restoring a branch, renaming a root folder or moving a folder to or from the top level.

Each connection follows your current permissions. Leaving a workspace suspends access. Rejoining restores only what you approved. Deleting a folder suspends explicit access to it. Restoring the original folder can restore that access during the 31-day recovery period. A replacement folder with the same name receives no explicit permission.

Use **Settings → MCP → Connected clients** to inspect and revoke individual connections. Hover over the connection time or focus it to see the UTC timestamp. Revoking a connection invalidates its tokens immediately. To change the selection, revoke the existing connection first, then reconnect. Approving a new connection leaves every earlier grant active.

## Undo and redo

Use **Undo** and **Redo** at the left of the Markdown toolbar. Each drag to resize an image counts as one edit. You can press Escape to deselect the image or click blank space and still use the shortcuts.

| Action | Mac | Windows and Linux |
| --- | --- | --- |
| Undo | ⌘Z | Ctrl+Z |
| Redo | ⌘⇧Z | Ctrl+Shift+Z or Ctrl+Y |

Live and Source share one history while the note stays open. Autosave keeps that history, and a new edit after Undo clears Redo. History starts fresh when you open another note, reload the page or replace your draft with different text using **Use latest**. When you edit the title or search field, the shortcuts apply to that field.

## Formatting shortcuts

Use these shortcuts with focus in the note body. The link command selects the current destination when editing an inline link.

| Action | Mac | Windows and Linux |
| --- | --- | --- |
| Insert or edit a link | ⌘K | Ctrl+Alt+K |
| Paragraph or heading 1–6 | ⌘⌥0 through ⌘⌥6 | Ctrl+Alt+0 through Ctrl+Alt+6 |
| Numbered list, bullets or checklist | ⌘⇧7, ⌘⇧8 or ⌘⇧9 | Ctrl+Shift+7, Ctrl+Shift+8 or Ctrl+Shift+9 |
| Check or uncheck a task | ⌘⌥Enter | Ctrl+Alt+Enter |

List formatting works on single-line items and plain paragraphs. Complex items with nested lists or continuation lines keep their Markdown structure. Use Source for those edits.

## Configuration

[Legacy setup instructions for 1.2.0](https://github.com/HashNuke/mimepad/blob/v1.2.0/docs/guide.md#accounts-and-upgrades)

On Linux and macOS the default config is `~/.config/mimepad/config.toml`, or `$XDG_CONFIG_HOME/mimepad/config.toml` when `XDG_CONFIG_HOME` is absolute. For a custom location, pass the same `--config` path to all three commands:

```sh
mimepad --config ./mimepad.toml init
mimepad --config ./mimepad.toml adduser alex
mimepad --config ./mimepad.toml
```

See the [sample configuration](../config.example.toml) for a server behind an HTTPS reverse proxy. Set `base_url` to the public origin without a path. The MCP URL is that origin plus `/mcp`. Existing configurations with only `oauth.resource` still work. If both settings are present they must agree. The `listen` address remains independent.

### Browser notebook

Visit the configured `base_url` and sign in with a local account. To make the notebook available behind a reverse proxy, forward `/`, `/assets/*`, `/fonts/*`, `/invite`, `/settings`, `/settings/mcp`, `/w/*`, `/notes/*`, `/drawings/*` and `/api/*` on that origin in addition to the MCP and OAuth paths. Preserve the request origin and use HTTPS for public access. Keep the restricted tunnel setup above separate if the notebook should remain private.

- Expand a folder to load its immediate children. Select its name to see every note and drawing in the branch, including collapsed folders. Use the folder menu to create, rename or move a subfolder. A compact location shows the nearest folder. Hover over it or focus the path control to see the full path.
- Open the account menu and choose **Settings** to change the time zone. Search checks note titles and Markdown bodies, plus drawing titles. Search starts across the workspace. Check the folder option to search only the selected branch. Changing folders resets that choice.
- Type directly into a note or switch to source. Images pasted or selected in the editor are stored in SQLite. PNG, JPEG, WebP and GIF uploads are limited to 8 MiB each and must pass decoder size checks.
- Press Tab or Shift+Tab in the note body to indent or outdent. A list item nests under the previous item, taking its children with it. Enter continues the list, Enter on an empty item steps out, and Shift+Enter adds a line inside the item. In ordinary text, indentation stops before Markdown would turn the paragraph into code. Press Escape followed by Tab or Shift+Tab to move focus out of the editor.
- In Live or a read-only note, click an image to select it. Use **Copy image**, ⌘C on Mac or Ctrl+C on Windows and Linux to copy the image as a PNG. Press Escape or click elsewhere to deselect. Switch to Source to edit the Markdown.
- Double-click an image or choose **Full screen**. Use the arrows or the Left and Right keys to visit the images in document order. Navigation stops at each end. Choose **Actual size** to inspect details and Escape to return. **Download image** saves the original file.
- In an editable note, drag a corner to resize an image. You can also focus the width handle and use the arrow keys. Escape cancels a drag. **Reset size** restores the default. Each occurrence keeps its own width after saving, and the original file stays intact. A width of 360 pixels appears in Source as `![Earth](/api/attachments/1){width=360}`. Readers without support for image attributes may display the braces as text.
- To show a drawing in a note, use Markdown such as `![Plan](/drawings/12)`. Click its thumbnail to open the board. To link back, drag a note from the list onto the board. Document and image links require access to the workspace.
- Deleting a folder removes the entire branch and moves its documents to Trash individually. Restore each document within 31 days. Its original folder and missing ancestors are recreated if necessary, with a suffix if the name is taken. Empty folders cannot be restored. Expired items become inaccessible even if the server was offline at the deadline. Cleanup runs at startup and hourly. Back up the entire database to include drawings and image data.

#### Secret folders

In **Personal**, choose **New → New folder** and check **Create as secret folder**. Give the folder a recognizable name and a unique passphrase of at least 15 characters. Save it in your password manager. **If you lose it, resetting your account password cannot recover the contents.**

Find secret folders at the bottom of the folder list. You can browse titles while locked. Select a document or choose **Unlock folder** to enter the folder password. **New note** and **New drawing** use the selected secret folder and ask you to unlock it first if needed. Create new Markdown notes and drawings here. The browser encrypts note bodies, drawing scenes and embedded drawing images before upload. Folder names and document titles remain readable, including in the database. Keep sensitive details out of names and titles.

- One unlock covers the whole folder in this tab. Opening a document or interacting with its contents restarts the idle timer. Background saves and searches do not. Use **Lock now** to lock all its documents together. Leaving the folder or reloading also locks it.
- Switching tabs immediately hides the content. The folder locks after 15 minutes idle or 15 minutes hidden, whichever comes first. To change either default, set positive whole minutes under `[secret_notes]` in the [configuration](../config.example.toml) and restart MimePad.
- **Search this folder** checks titles and note text on this device. It can download every encrypted note, including unopened ones. Narrow the query if more than 100 documents match. Workspace search and connected MCP clients cannot see these documents.
- Wait for **Saved** before closing the tab. After a failed save, unlock the folder in the same tab, reopen the document and retry. Closing the tab or reloading can lose unsynced changes.
- Restore deleted documents from **Folder Trash** within 31 days. To permanently delete an entire folder, use its folder menu, verify your account password and type the folder name. This also removes the folder’s Trash.

Use HTTPS or trusted loopback. A database copy exposes metadata such as sizes and revisions. Someone with that copy can try guesses against a weak password. Use a trusted device and server. An altered web client can capture your password. Copies you make outside the app, including clipboard contents, stay outside the folder’s protection.

#### Workspaces and invitations

Choose the workspace name below **New** to switch workspaces or create one. Everyone has a private **Personal** workspace. Signing in at the home page opens the last workspace you used, or Personal if you no longer have access. In 1.2.0, MCP clients use Personal. In 1.4.0, each connection can use the workspaces and folders you approve, subject to your current role.

Open **Workspace settings** to manage the workspace. Admins can change its name or URL independently. Personal has a fixed name. Changing a URL retires the old address, so share fresh links after a change. Copy an open document’s address from your browser. The recipient must already have access.

In a shared workspace, open **Members** to invite someone by username or generate a one-time link. Choose their role before sending the invitation. Share links privately. An untargeted link allows anyone holding it to join. Invitations expire after seven days. Recipients can sign in or register from the link and must explicitly accept. Existing users can also open **Invitations** from their account menu.

| Role | Access |
| --- | --- |
| Viewer | Browse, search, read and manage personal favorites |
| Editor | Viewer access plus editing, organizing, uploading, moving documents to Trash and restoring them |
| Admin | Editor access plus permanent deletion, workspace settings and membership management |

Roles apply separately in each workspace. The last Admin must appoint another Admin before leaving. Leaving removes your favorites in that workspace and keeps shared documents in place.

Lists load 50 summaries at a time. Scroll or choose **Load more** to continue. Open a row to fetch its contents. By default, search covers the entire workspace. Open **Trash** to search deleted documents separately.

#### Markdown tables

Live table previews require v1.2.0 or later. Earlier builds show the Markdown source.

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

Download the archive for your machine and `SHA256SUMS` from the same [GitHub release](https://github.com/HashNuke/mimepad/releases). For example, the v1.7.0 archives are `mimepad-v1.7.0-x86_64-unknown-linux-gnu.tar.gz` for Linux x86-64 and `mimepad-v1.7.0-aarch64-apple-darwin.tar.gz` for Apple Silicon macOS. Substitute the tag you downloaded in the commands below.

In a clean download directory, run the pair of commands for your system. Stop if the checksum does not report **OK**.

```sh
# Linux x86-64
archive=mimepad-v1.7.0-x86_64-unknown-linux-gnu.tar.gz
grep -F "  $archive" SHA256SUMS | sha256sum -c -

# macOS Apple Silicon
archive=mimepad-v1.7.0-aarch64-apple-darwin.tar.gz
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
```

Extract with `tar -xzf "$archive"` and check `./mimepad --version`. For a new installation, put the executable on your PATH and follow [manual setup](../README.md#manual-setup). For an existing installation, follow the upgrade steps below before replacing anything.

### Accounts and upgrades

Builds with update notices show the running version in the account menu. For older releases, including the published v1.1.0 archives, use `mimepad --version` instead. When a newer stable release is available, **View changelog** opens that release on GitHub. The server checks GitHub in the background once a day, sending no notebook or account data. If GitHub is unreachable, the notebook keeps working and the menu uses the last successful check. Set `MIMEPAD_DISABLE_UPDATE_CHECK=1` on the service to stop future requests while keeping the cached result. All upgrades are manual.

1. Download and verify the release as described above.
2. Stop the service and back up the files described below. Keep the previous executable with the backup.
3. Replace the executable at the path used by the service. Run that exact path with `--version` and check the result against the release tag.
4. Restart the service with its existing config. Reload the notebook, sign in, verify the running version in the account menu if available and open an existing note.


Stop the old service before starting the new binary or running its account commands. Save a private backup of the config and the complete SQLite database, including any associated journal or WAL files. On first open, MimePad upgrades versions 5 through 13 to version 14 using compiled Laravel migrations. Upgrading from 1.5.0 preserves your folder hierarchy. When upgrading from an earlier version, existing folders stay at the top level. Allow extra time and disk space for the first build of the local SQLite full-text index on those older installations. Single-user installations keep their folders, notes and grants under `owner`. Each existing account keeps its notebook in Personal. Earlier binaries cannot open the upgraded database. The built-in issuer imports the legacy Argon2id hash into SQLite and removes `oauth.owner_password_hash` from the writable config after committing. Existing passwords keep working. Clients with a grant that includes `notes` retain notebook access. When refreshing, omit the scope or request only `notes`. Clients that repeat a retired scope must update their configuration. Grants without `notes` no longer authorize access or refresh.

If cleanup fails, restore write access and retry. A conflicting legacy hash stops startup. Verify that the database and config belong together before removing the obsolete field. To roll back, stop the service and restore the matching pre-upgrade database and config together before running the old binary. Changes after that backup will be lost on rollback.

### Create an account

After `mimepad init`, choose a username and run this command in your terminal.

```sh
mimepad adduser alex
```

Enter the password twice. Both entries are hidden. If they differ, run the command again. Start or restart MimePad after creating the first account and sign in with the username you chose.

Use the same command for each additional account. Everyone starts with a private Personal workspace and can create more workspaces or join by invitation. Existing accounts keep their names and data. The older `add-user` spelling still works.

To reset an existing password, run `mimepad password alex`. This revokes that account’s OAuth grants.

If an older notebook has no configured password, recover it with `mimepad password owner` before adding accounts. This keeps the original notebook separate from new users.

### Scripted setup

```sh
mimepad adduser alex --password-stdin < /run/secrets/mimepad-password
```

Supply one nonempty UTF-8 password of at most 4096 bytes from a protected file or pipe. The command reads through EOF, preserves spaces and removes one optional final LF or CRLF. It skips both prompts. Empty input, additional lines and duplicate usernames fail without overwriting an account. Keep passwords out of command arguments and shell history.

External introspection retains single-owner behavior. Manage revocation at the external provider. External access is limited to Personal. Every accepted external token acts for the owner within its granted scopes. Local account sign-in is unavailable in this mode.

#### MCP client changes in 1.4.0

Existing notebook connections stay limited to Personal and may have no recorded connection date. Revoke the old connection before reconnecting to choose other workspaces. Refresh your client’s tool list after upgrading. If you maintain scripts or saved calls, use `list_workspaces` without arguments to discover accessible workspaces. Pass the numeric `workspace_id` as the first argument to every other tool. Switching workspaces in the browser has no effect on a tool call.

Remove calls to `create_thread`, `list_threads`, `read_thread`, and `send_to_thread`. These four tools are no longer available.

### Editing notes over MCP

Refresh the tool list after upgrading. Existing scripts must now pass `revision` to `edit_note`. Use the value returned by `read_note` or `create_note` for the same workspace and note. Every page includes the revision of the entire Markdown body. Renaming or moving the note does not advance this revision. If it changes between pages, reread the note before preparing a patch.

A successful edit returns the resulting revision. A patch that leaves the text unchanged keeps the current revision. If another writer saved first, MimePad rejects the stale patch even when the target lines still match. On `document revision changed`, read the latest text, reconsider the patch and submit it with the revision you just read. MimePad never merges edits automatically.

### Storage

On first startup MimePad creates the configured directory and opens or creates `mimepad.sqlite3` inside it. New installs default to `~/.mimepad/mimepad.sqlite3`. An explicit `repository_path` takes precedence. On upgrade, if the only default-location database is `~/notes/mimepad.sqlite3`, MimePad continues using it. New databases start empty using `src/schema.sql`. On restart, MimePad opens its existing database. An incompatible database causes startup to fail.

Keep the data directory private. The database contains both notes and OAuth grants. Use SQLite’s backup facility for a live backup, or stop MimePad before copying the database.

Both note timestamps start at creation. Content changes update `updated_at`.

Approval codes expire after five minutes. Access tokens last one hour. Refresh tokens rotate on use and expire after 30 days. SQLite stores only hashes of the codes and tokens. A client can revoke its grant at `/oauth/revoke`. By default any public OAuth client can request approval using its HTTPS client metadata document as its client ID. MimePad verifies that the document identifies the client and lists the requested callback. For native clients with a registered portless HTTP loopback callback, the local port may vary. The consent screen shows the exact client ID in the info tooltip. Each grant belongs to the client you approve. Setting `oauth.client_metadata_url` explicitly restricts the server to that one client. Remove that optional setting to accept new clients without changing the config.

### Existing external OAuth providers

Existing setups can continue delegating consent and token issuance to their provider. Add all three keys under `[oauth]`: `issuer`, `introspection_url`, and `client_id`. Set `MIMEPAD_INTROSPECTION_SECRET` in the server environment. The provider must return an active access token with the configured resource audience and the `notes` scope. MimePad validates these tokens by introspection on each request.

## Tests

Run `cargo test --locked`. The tests use disposable data directories, SQLite databases and configuration files under the repository’s gitignored `tmp/`. They exercise empty database initialization, the notebook tools, concurrent patches, external introspection, built-in OAuth consent, token rotation, revocation and restart persistence.

## Releases

Review changes on Fridays. Publish when there are user-facing changes and ship urgent fixes as needed. Use a patch bump for compatible fixes, a minor bump for compatible features and a major bump for breaking changes.

1. Run `bin/bump-version patch`, `minor`, or `major` with Python 3.11+. It updates the package in both Cargo.toml and Cargo.lock.
2. Add a dated section at the top of CHANGELOG.md, such as `## 1.1.0 - 2026-12-19`. Commit the notes and version bump, then push to main.
3. Run `bin/release` from clean main to create the annotated local tag. Push the exact tag printed by the script to start publication.

GitHub Actions runs formatting, Clippy, and tests for pull requests and main. Release tags run the same checks, build Linux x86-64 and macOS Apple Silicon binaries, and publish the archives and SHA-256 checksums in GitHub Releases. Versions 1.0.0, 1.1.0, 1.2.0, 1.4.0, 1.4.1, 1.4.2, 1.5.0, 1.6.0, 1.6.5 and 1.7.0 ship on GitHub only. For other tags, a separate job publishes the same tagged package to crates.io using the repository secret `CARGO_REGISTRY_TOKEN`. The first upload requires a crates.io token that can publish a new crate. If one destination fails, use **Re-run failed jobs** on the release workflow after fixing the issue.
