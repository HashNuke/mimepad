# Changelog

## 1.7.0 - 2027-01-01

- Use **Undo** and **Redo** on the Markdown toolbar or press ⌘Z and ⌘⇧Z on Mac. On Windows and Linux, use Ctrl+Z and Ctrl+Shift+Z or Ctrl+Y.
- Undo an image resize in one step, even after pressing Escape or clicking blank space. Editing the title or search field leaves the note body alone.
- Live and Source share the open note’s history across autosaves and retries. Switching notes, reloading the page or replacing a draft with different text starts a fresh history.
- On narrow phones, tap the clock to see when the note was created and last edited.

## 1.6.5 - 2027-01-01

- In the note body, Ctrl+K deletes the selection or clears from the cursor to the end of the line. Focus stays in the editor.
- Use Tab and Shift+Tab to indent and outdent. Enter continues a list or steps out of an empty item. Press Escape followed by Tab to move focus out of the editor. New shortcuts let you edit links, switch heading levels, format lists and check off tasks.
- Click an image in Live or a read-only note to select it. Use **Copy image**, ⌘C or Ctrl+C to copy it as a PNG. Double-click to open the full-screen viewer. Use the arrow keys or on-screen arrows to browse images in document order. Navigation stops at each end. **Download image** saves the original file.
- Drag a corner to resize an image. MimePad saves each occurrence’s width in the Markdown, for example `![Earth](/api/attachments/1){width=360}`. Readers without image attribute support may show the braces as text. Consecutive images now leave room for the selection outline and resize handle.

## 1.6.0 - 2026-12-22

- **Stop MimePad and back up your database and configuration before upgrading.** Starting MimePad or running an account command upgrades the MimePad database schema to version 14. To return to an earlier version, restore the backup and the previous executable.
- In Personal, choose **New → New folder** and check **Create as secret folder**. The browser encrypts note bodies, Excalidraw drawings and embedded images before uploading them. Folder names and document titles remain readable. **Keep the folder password safe. Resetting your account password cannot recover it.**
- Browse titles while locked. Open a document to unlock the folder in that tab. Search titles and note text inside the unlocked folder, including notes you haven't opened. Secret documents stay out of global search and MCP.
- Lock a folder manually or let it lock after 15 minutes of inactivity or 15 minutes in a hidden tab. Configure both timers under `[secret_notes]`. Deleted secret documents stay in the folder’s own Trash for 31 days.

## 1.5.0 - 2026-12-22

- **Back up your database and configuration before upgrading.** Starting MimePad or running an account command upgrades the MimePad database schema to version 13. Existing folders become top-level folders. The first open builds a local search index and may need extra time and disk space. Restoring your backup is required to go back to an earlier binary.
- Create, rename and move subfolders in the sidebar. Selecting a folder shows notes and drawings from the entire branch, including collapsed folders. Hover over a compact location or use the path control to see the full location.
- Search all document titles and Markdown note bodies. Narrow results to the current branch with the search checkbox. The SQLite trigram index stays local and moving an unchanged note leaves its indexed text alone.
- Deleting a branch moves its documents to Trash for 31 days. Restoring a document recreates missing parent folders. Empty folders cannot be restored.
- MCP folder grants still apply to individual folders. Select children separately to share them. Tools keep flat folder keys, so use the values returned by `list_folders` instead of joining path segments.

## 1.4.2 - 2026-12-20

- Laravel Rust models and relationships now handle routine storage operations across documents, workspaces, accounts and OAuth grants. The browser UI, MCP tool contracts, revision checks and database schema (version 12) are unchanged.
- MimePad batches attachment checks when saving documents with multiple images. Browser and MCP requests share document services. Document reads and copies respect folder visibility.
- **Upgrading from before 1.4.0?** Stop MimePad and back up your database and configuration first. Review the [1.4.0 migration and MCP changes](https://github.com/HashNuke/mimepad/releases/tag/v1.4.0), including workspace selection and required note revisions.

## 1.4.1 - 2026-12-20

- MimePad now uses Laravel Rust models and database connections for SQLite access. Schema version 12, the browser UI, MCP tool contracts and revision checks are unchanged from 1.4.0.
- Browser and MCP actions share document writes. Opening linked notes and drawings now looks up references in batches. Listing connected clients no longer loads each grant separately.
- **Upgrading from before 1.4.0?** Stop MimePad and back up your database and configuration first. Review the [1.4.0 migration and MCP changes](https://github.com/HashNuke/mimepad/releases/tag/v1.4.0), including workspace selection and required note revisions.

## 1.4.0 - 2026-12-20

- **Back up the database and configuration before upgrading.** Starting MimePad or running an account command migrates SQLite to version 12. Earlier binaries require the previous backup.
- **Breaking MCP change.** Refresh the tool list. Call `list_workspaces` for discovery, then pass a numeric `workspace_id` to every other tool. Existing grants containing `notes` retain Personal access. Agent-only grants stop working. Host agent threads and their four tools have been removed.
- **Breaking edit change.** Pass the Markdown body `revision` from `read_note` or `create_note` to `edit_note`. Stale patches are rejected even when the target lines still match. Reread the note and review your changes before retrying. Successful edits return the resulting revision.
- Approve specific workspaces and folders or include future ones. Inspect and revoke connections under **Settings → MCP**.
- Choose your first username with `mimepad adduser alex`. Password resets now require a username. Manage time zone and theme under **Settings → General**.
- Edit fenced Markdown as code blocks, refresh the document list without duplicate placeholders and recover deleted documents for 31 days.

## 1.2.0 - 2026-12-20

- **Stop the service and back up your database and configuration before upgrading.** Starting MimePad or running an account command upgrades the database to schema version 11. To roll back, restore the previous database, config and binary together.
- Share notebooks through workspaces with Admin, Editor and Viewer roles. Invite people by username or a one-time link. Your existing notebook stays in Personal, which is also where MCP tools operate.
- Search an entire workspace and scroll through 50 summaries at a time. Open a note or drawing to load its contents. Use workspace links to share documents with members.
- Preview and restore individual documents from Trash for 30 days, including documents from deleted folders.
- Edit Markdown tables directly in the notebook. Read and write with bundled DM Sans and DM Mono on all platforms.
- See the running version and available updates in the account menu. The server checks GitHub daily. Set `MIMEPAD_DISABLE_UPDATE_CHECK=1` to disable checks. Upgrades remain manual.

## 1.1.0 - 2026-12-19

- **Back up the database and configuration before upgrading.** Starting MimePad or running an account command upgrades supported databases to SQLite schema version 9. Restore the backup to roll back.
- Open the private notebook at the configured base URL. Edit Markdown and Excalidraw drawings, paste images, search, star documents and recover deleted items from Trash for 30 days.
- Insert editable CSV tables and charts, MathML, Mermaid and PlantUML diagrams into drawings. Use the new drawing and image MCP tools with the Notes grant.
- The standalone executable includes the frontend and local renderer assets. Building from a source checkout also requires Node.js and npm.

## 1.0.0 - 2026-12-19

- **Back up the database and configuration together before upgrading.** Stop the old service first. The first startup or account command migrates SQLite versions 5–7 to version 8. Older binaries cannot open the upgraded database. See the [upgrade guide](docs/guide.md#accounts-and-upgrades).
- Give each local user private Markdown notes and folders. Run `mimepad add-user alice` to create an account or `mimepad password alice` to reset its password and revoke its grants. Only the owner can authorize coding agents.
- Preserve existing note IDs, Markdown, timestamps and OAuth grants under the owner account. Import the built-in owner's Argon2id hash from TOML into SQLite. External OAuth introspection remains single-owner.
- Run the MCP service on Laravel Rust with embedded migrations. Configure the public origin with `base_url` or keep using `oauth.resource`.

## 0.3.1 - 2026-12-08

- Refresh the README with a quick start, a copyable background-service setup prompt, and a concise overview of the MCP tools.

## 0.3.0 - 2026-12-08

- Run `mimepad init` to configure the projects directory, data directory, and MCP URL. Existing configuration files are preserved.
- New installations store notes and OAuth grants in `~/.mimepad/mimepad.sqlite3`. Existing databases and explicit data directory settings continue to work.
- Include the Apache 2.0 license and attribution notice in binary and source packages.

## 0.2.0 - 2026-12-08

- Manage Markdown notes and flat folders over MCP, with SQLite storage and numeric note IDs.
- Grant Notes and Agents access independently through owner-approved OAuth.
- Create, list, read, and send messages to local agent threads. Select a project, including a nested project, and optionally set the model and reasoning effort.
- Steer an active thread or queue a follow-up for delivery after its current work finishes.
