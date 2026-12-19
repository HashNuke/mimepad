# Milestone: Markdown notebook and Excalidraw canvases

**Design approved for integration at `3c7a365`.** [Browse the Storybook designs and interaction checks](notebook-storybook.md). The user approved the current notebook designs, including the revised sign-in states, on 2026-12-19.

**Scope.** Open MimePad in a browser to read and edit the same Markdown notes that assistants use through MCP. Choose **New note** to write Markdown or **New drawing** to arrange text, images, drawings and links to notes on an infinite board. All document types live in the existing flat folders and appear together in browser search.

## Implementation tasks and checkpoints

Use this checklist to track production delivery. The sections below specify the storage, editor and MCP contracts. The [Storybook catalogue](notebook-storybook.md#all-stories) is the visual reference. For production tasks, check off each item once its behavior works in the running app and its tests pass. Record the revision and verification evidence at each checkpoint.

**Browser integration.** The app at `9b27533` includes the signed-in workspace, Markdown editing, image uploads, editable boards and linked previews. The [updated insert dialog](notebook-storybook.md#drawings--components--insertsource) at `f1a54ae` was approved by the user for integration on 2026-12-19. The user also approved all remaining UI work for this milestone, including upload retry. The shared production insert adapter landed at `8176f8f`. The user retained the optional CSV bar chart and requested the official PlantUML engine and a separate TypeScript extension boundary.

**Integration progress.** The server now has a v9 upgrade path (`ea31e22`), local browser sessions (`6650b28`), owner-scoped library commands and revision checks (`ff94d68`), Trash recovery and expiry (`baee7ef`), validated image delivery (`bcb1eb5`) and reference tracking (`4529a16`). Existing HTTP and SQLite tests cover these paths. Drawing tools landed in `73794c9`.  Rust formatting and Clippy with warnings denied passed.

**Browser evidence at `9b27533`.** Chromium verified sign-in, a time-zone change, a Markdown note, a pasted PNG and a CSV board across reloads. Built an extracted Cargo package offline and ran it with an empty executable search path against a restored SQLite backup. On a phone viewport the note loaded its image and drawing thumbnail, which opened the board. On desktop, checked sign-out, a direct drawing link through login, body and drawing-title hits, and misses for folder names and scene text. With search filtered, deleting the folder counted both documents. Trash showed one group and 30 days remaining. Permanent deletion focused Cancel, Escape returned to Trash, and restoring the folder survived reload. In two tabs, a concurrent edit opened the comparison dialog. **Keep my draft** preserved the local change across reload. These were interim checks before the final renderer assets were added.

**Implementation verification at `b94b2f1`.** The checks below used disposable data under `tmp/`. Approval of the designs and verification of the running code are separate from releasing it.

| Checkpoint | Evidence |
| --- | --- |
| 1 | Rust tests exercised fresh and upgraded databases, retries, two users and revision checks. Opened an actual v7 fixture with the packaged build. Note 42 kept its folder, title, CRLF body and timestamps through the v9 upgrade and first read. |
| 2 | Chromium signed in through a direct link and verified persisted time zone, a device theme scoped by account (`02d0d88`), sign-out, and phone navigation. Collapsing the sidebar and focusing a document now survives a resize to 390 px and Back (`b94b2f1`). English and Spanish presentation checks used both themes. Read-only states are covered by stories. The current app serves private writable notebooks with no sharing roles. |
| 3 | Verified body-only and drawing-title searches, misses, a star and duplicate on an inactive row, independent edits and a saved folder color. HTTP tests also cover moves, folder renames, title changes and punctuation in bound values. |
| 4 | Verified focus on opening a blank note (`147e8a4`), first-line title, Escape, manual title persistence, source toggle, heading menu and two-tab conflict recovery. MCP read the browser edit to note 42 and patched a second paragraph. Chromium showed both changes after reload. CRLFs survived. |
| 5 | Disabled the network during paste and retried the same file (`19e9396`). A note and drawing shared attachment 1. Removing it from the board preserved the note image. Anonymous access returned HTTP 401. MCP tests check deduplication and rejected imports. |
| 6 | Dropped two notes onto a drawing, opened a card and edited the original. Reopened the drawing and verified current card text and a linked thumbnail. A real MCP client read both IDs and a bound arrow and edited an image position. Tests also cover unbound arrows, unavailable targets and current excerpts (`000d9d8`). |
| 7 | Reopened the restored board in the packaged app. Updated CSV table, bar chart, MathML, Mermaid and PlantUML sources in place. IDs and positions stayed stable. MCP returned updated sources. The Shapes option produced native elements. Invalid PlantUML retained the last good preview. |
| 8 | Verified folder recovery across reload, one grouped Trash entry, permanent-delete confirmation, Cancel focus, Escape and pinned controls on a short screen. Database tests cover name collisions, deadline enforcement, repeated cleanup and owner isolation. |
| 9 | Rustfmt, Clippy with warnings denied, 17 Rust tests, 17 frontend tests, TypeScript and the Storybook build passed. All 81 stories completed in Chromium. Cargo verified the generated archive offline (`dc713ec`). Ran the packaged executable without Node behind loopback Caddy and checked discovery, direct URLs, restored SQLite data and restart. |

**Distribution.** The 460-file Cargo archive measured 20.9 MiB compressed. It includes local fonts and renderer assets. This exceeds the [default crates.io upload limit](https://doc.rust-lang.org/stable/cargo/reference/publishing.html). Local installation and public registry publication are separate. No release, upload or production migration was performed.

**Order.** Complete 0–3 first. Develop the editor in 4 alongside the upload API in 5. Connect uploads to the editor before starting 6. Stage 7 uses the board from 6. Stage 8 can start after 6 while renderer work continues. Finish 9 after both 7 and 8.

| Stages | Storybook areas to review |
| --- | --- |
| 2–3 and 8 | [Workspace](notebook-storybook.md#notebook--workspace), [Sign-in](notebook-storybook.md#account--signin) and [Settings](notebook-storybook.md#account--settings) |
| 4–5 | [Markdown editor](notebook-storybook.md#notebook--components--markdowneditor), [Note](notebook-storybook.md#notebook--components--note) and [Save status](notebook-storybook.md#shared--savestatus) |
| 6–7 | [Board](notebook-storybook.md#drawings--board) and [Source inserts](notebook-storybook.md#drawings--components--insertsource) |

### 0. Review and approve the designs

- [x] Map every user flow below to its canonical story. Fill gaps in the catalogue, including upload and rendering failures, permissions, restore name collisions and near-expiry Trash items. Use typed fixtures and callbacks with the same presentation components that ship.
- [x] Review desktop and phone layouts in light and dark themes, English and Spanish. Check keyboard navigation, visible focus, contrast, long text, touch controls, dialogs and reduced motion. Verify loading, refreshing, validation, empty, error, retry, disabled and read-only states.
- [x] From `frontend/`, run `npm run storybook`, `npm run typecheck` and `npm run build-storybook`. Exercise interactions in Chromium with `agent-browser` and share the [story links](notebook-storybook.md#all-stories).

**Checkpoint 0.** The user approved the full catalogue at `3c7a365` for integration. This covers presentation and interactions only. Return material design changes for review. Storybook build and type checking passed. Verified the additional restore name collision and render failure interactions on desktop and phone in Chromium.

### 1. Private storage and API foundations

- [x] Add forward-only Laravel migrations in `database/migrations/`. Keep the v7 bootstrap intact. Cover [documents and attachments](#sqlite-storage-and-attachments), folder colors, favorites, automatic titles, revisions, user preferences and [Trash](#trash-and-retention). Advance SQLite compatibility when older binaries could misinterpret new data.
- [x] Scope every operation to the authenticated user. Keep IDs stable across edits, moves, Trash and restore. Authorize related documents, folder destinations, image references and linked notes as well as direct reads. Preserve public integer IDs and distinguish a note from a drawing with the same ID.
- [x] Use thin HTTP and MCP controllers, shared application services for policy and transactions, and owner-scoped repositories for persistence. Preserve existing Markdown tools and folder behavior. Define revision checks, validation failures, access rules and the [absolute links](#base-url-and-mcp-links) returned by each tool.

**Checkpoint 1.** Test fresh installation, upgrades from supported databases and repeated startup in disposable repositories under `tmp/`. Compare existing Markdown bytes, IDs, folders, timestamps and ownership. Verify two users can have identically named folders without sharing data. Run existing OAuth and MCP regression tests.

### 2. Sign-in, settings and responsive workspace

- [x] Connect the React and TypeScript views to the authenticated app. Implement sign-in, pending and rejected sign-in, session expiry, and sign-out. Place left-aligned **Settings** and **Sign out** in the account menu.
- [x] Save each user's time zone from the searchable Settings picker. Support city, region and offset searches, local time, no matches, saving and retry. Apply the saved zone to timestamps and date groups without changing stored instants.
- [x] Use shared controls, theme tokens, CSS Modules for layouts and animations, and the existing fonts. Localize strings, counts, dates and errors with React Intl from the first revision. Support English and Spanish, light by default and dark throughout.
- [x] Build the folder sidebar, document list and editor panes. Support collapsing the sidebar, expanding the editor, phone navigation and Back. Preserve the active document and draft while switching layouts. Open stable note and drawing URLs directly after authentication.
- [x] Use matching skeletons for async loads and keep existing content visible during refresh. Announce loading and errors, prevent duplicate submissions, preserve input on failure and clear pending states on completion or cancellation.

**Checkpoint 2.** Sign in, load a private notebook, change time zone, reload and verify localized dates. Exercise a failed save, keyboard focus, narrow screens and sign-out. Confirm a second account cannot see the previous user's data or preferences.

### 3. Library, folder actions and search

- [x] Provide **All documents**, **Notes**, **Drawings**, **Favorites** and flat folders. Show document type, title, preview, folder and date. Sort by recently edited or title. Distinguish an empty folder, no selection, a failed load and no search results.
- [x] Open the targeted row's menu by right-click, Shift+F10, the context menu key or the ellipsis. Support open, favorite or unfavorite, rename, move, duplicate and move to Trash. A duplicate gets a new ID and independent editable content. Respect read-only access.
- [x] Create and rename folders, choose one of six theme colors and create notes or drawings directly inside a folder. Validate invalid and duplicate names. Preserve contents and color when renaming. Wire deletion in stage 8 once recovery is available.
- [x] Focus search with Ctrl+K or ⌘K. Search across active documents, matching note titles and full Markdown bodies, and drawing titles only. Ignore folder names, drawing descriptions and scene text. Show matching body text with the match highlighted. Show **No results** with the query, search scope and **Clear search** when nothing matches. Clearing restores the previous scope.

**Checkpoint 3.** Test actions on a row other than the open document. Reload to verify changes. Check a title-only hit, body-only hit, drawing title, drawing-only text, folder-only text and a miss. Verify note and folder actions here. Repeat with saved drawings after stage 6 and trashed documents after stage 8.

### 4. Markdown editing and revision conflicts

- [x] Open writable notes directly in CodeMirror 6 live preview. Preserve [Markdown source](#markdown-stays-markdown) across live and source modes. Hide formatting markers away from the caret, toggle tasks and retain editable source for unsupported syntax. Render a read-only view without mutation controls.
- [x] Start writing immediately when creating a note in a folder. From a collection, choose a folder and allow a blank title. Derive up to 100 characters from the first line, stripping a leading Markdown heading marker. Use a localized untitled fallback. Keep automatic naming until a manual override. Preserve existing saved titles and keep body headings independent.
- [x] Edit the title inline in the top bar. Enter or blur commits and Escape cancels. Follow the save indicator with evenly spaced favorite, source and expand icons in that order. Keep the editor compact at the top without a full-width focus border.
- [x] Fix the formatting toolbar in a second row. Include Paragraph and H1–H6, bold, italic, inline code, bulleted lists, tasks, links and image insertion. Show last edited at the right and creation time on hover, focus or tap.
- [x] Autosave with revision checks. Show editing, saving, saved, failure and retry states. Keep the draft on conflict, compare both versions and offer **Use latest** or **Keep my draft**. Reuse this behavior for drawings.

**Checkpoint 4.** Round-trip existing notes through browser and MCP. Verify no-op reads preserve bytes and timestamps, toggling source preserves undo and selection, and a targeted edit preserves unrelated syntax and line endings. Simulate a failed save and a concurrent MCP edit. Verify a manual title survives later body changes and restart.

### 5. Image uploads and retrieval

- [x] Connect paste and file selection to authenticated multipart uploads. Show upload progress, failure and retry. Insert a relative Markdown link only after success and retain the draft on failure.
- [x] Implement the [three image tools](#document-types-and-mcp-tools), including validation, bounded public HTTPS imports, native MCP image reads and absolute attachment URLs.
- [x] Store bytes and references in SQLite. Deduplicate identical bytes while enforcing document ownership. Update references transactionally for browser and MCP edits. Recheck references before collecting unused uploads.

**Checkpoint 5.** Paste a screenshot, upload identical bytes through MCP and verify one stored copy. Test invalid images, oversized uploads, rejected URL imports and unauthorized reads. Restart and reopen the note. Repeat the shared-image test with a board in stage 6.

### 6. Excalidraw and machine-readable drawings

- [x] Connect the [Excalidraw editor](#canvas-experience) to native scene storage and attachment mappings. Restore editable elements, groups, bindings, images and persistent settings after reopening. Handle read-only access, autosave, retry and conflicts.
- [x] Drag a note onto a board, open the linked original and refresh its preview after edits. Show live drawing thumbnails in notes. Removing a card leaves the original note intact.
- [x] Implement `create_drawing`, `read_drawing`, `edit_drawing` and `search_drawings`. Support [compact and structured reads](#machine-readable-canvases), stable element IDs, targeted edits, title-only search and absolute links. Keep Markdown tools specific to notes.

**Checkpoint 6.** Create a board in the browser, edit it through MCP and reopen it after restart. Verify bound and unbound arrows, editable text, linked notes and images. Confirm the search results change with the title. Remove one of two shared image references and verify the other still loads.

### 7. Source-editable canvas inserts

- [x] Implement local preview, insert, reopen, edit and regenerate for each [supported format](#rendered-content-within-a-drawing). Preserve original source in machine-readable reads. Keep the last good rendering and the user's draft on error.
- [x] Render CSV as a movable, resizable table. Test quoting, embedded newlines, empty cells and leading zeros. Offer charts for compatible numeric data.
- [x] Render MathML locally with MathJax. Render Mermaid locally and offer shape conversion for supported diagrams with a clear explanation of how subsequent edits behave.
- [x] Evaluate local PlantUML rendering for syntax coverage, licensing and packaged size. Record the choice and supported subset before shipping. Keep private source on the user's machine or MimePad server.

**Checkpoint 7.** Insert all four formats on one board using inputs different from the sample stories. Reopen after restart, change each source and verify both the new preview and MCP read. Test malformed input and verify rendering works without third-party network requests.

### 8. Trash, recovery and scheduled deletion

- [x] Pin Trash above the account menu while collections and folders scroll. Show the empty state, one count per deleted group or individual document, original folder or contents, and time remaining.
- [x] Confirm moving an individual document or an entire folder to Trash. For a populated folder, count all affected notes and drawings even when the list is filtered. Explain the 30-day window and how to move items out first.
- [x] Restore folders with their colors and documents. Add a numeric suffix if the folder name is occupied. Recreate a missing original folder when restoring a single document. Require a separate permanent-delete confirmation. Focus Cancel and let Escape return to Trash.
- [x] Implement the [retention job](#trash-and-retention) and enforce expiry on reads and restores. Keep shared attachments available to surviving documents.

**Checkpoint 8.** Run the controlled-clock tests below. Verify hidden items stay out of browser and MCP results, restoration survives restart, and manual purge, scheduled cleanup and repeated runs preserve unrelated data. Check the pinned controls on a short landscape phone.

### 9. Package and verify the release

- [x] Build and embed the production frontend, local fonts, editors and renderer assets in the Rust binary. Exclude Storybook, fixtures and development tooling. Include the required assets in Cargo packages and release builds.
- [x] Verify [delivery and access](#delivery-and-access), direct links, reverse proxy configuration and OAuth discovery. Exercise a clean install and a disposable upgraded notebook without the frontend checkout, Node.js or a CDN.
- [x] Run Rust formatting, lint and tests, frontend type checking and the Storybook build. Repeat the approved flows in the running app with Chromium on desktop and phone. Record the tested revision, results and any remaining limitations.

**Checkpoint 9.** Complete the [end-to-end scenario](#what-success-looks-like) using the packaged binary. Verify the app survives restart and a SQLite backup restores notes, boards and images. Record implementation acceptance separately from design approval.

## Document types and MCP tools

Markdown notes and Excalidraw drawings are the first two document types. A drawing is the saved document and the canvas is its editing surface. Each type owns its storage format, editor, search text and MCP operations. Share folder browsing, navigation, search results and attachment storage. Identify a document by its type and integer ID together so note 7 and drawing 7 can coexist.

| Scope | Tools | Contract |
| --- | --- | --- |
| Markdown | `create_note`, `read_note`, `edit_note`, `grep_notes` | Preserve existing signatures and Markdown behavior. |
| Excalidraw | `create_drawing`, `read_drawing`, `edit_drawing`, `search_drawings` | Create returns a `drawing_id`. Read and edit address a drawing by that ID. Search matches drawing titles only. |
| Image upload | `upload_image_as_base64` | Accept `data_base64` and `mime_type`. Decode the image and verify its type. |
| Image import | `upload_image_from_url` | Accept `url`. Fetch the image once and store a local copy. |
| Image retrieval | `read_image` | Return the stored image by `attachment_id`. |

All three MCP image tools require the Notes grant. The browser continues to send an authenticated `multipart/form-data` request with a binary `file` part. Both MCP uploads and browser uploads validate the image bytes, enforce size limits, deduplicate in SQLite and return `attachment_id`, `mime_type` and `size_bytes`. Uploads neither accept nor return Markdown.

For URL imports, accept only public HTTPS destinations. Reject embedded credentials, non-public network addresses and redirects. Connect only to a validated address, use a bounded timeout and stop reading at the size limit. Never forward MimePad credentials. Opening the document later uses the stored bytes even if the source URL expires.

Placement belongs to the document editor or calling client. Build a Markdown image link from the attachment ID for `create_note` or `edit_note`, or pass the ID and canvas coordinates to `create_drawing` or `edit_drawing`. Browser paste handles both steps in one gesture. Unused uploads follow the same cleanup policy as other unreferenced attachments.

Adding another document type should extend the creation menu and register its own editor, storage and tools without changing how existing tools interpret their inputs.

## Markdown stays Markdown

Existing notes are available immediately after upgrade. Preserve every row in `notes`, including its integer `id`, folder, title, exact Markdown source and timestamps. Adding canvas support requires no conversion of existing content. Opening, previewing or closing a note without edits must leave the stored bytes and timestamps untouched.

| Operation | Browser | Existing MCP contract |
| --- | --- | --- |
| Create | Write a Markdown note in a folder and open it at a stable URL. | `create_note` returns the database-generated `note_id`. |
| Find | Search note titles and full Markdown bodies, and drawing titles only. Label hits by type. Show an explicit no-results message and a clear action for unmatched queries. | `grep_notes` continues to search Markdown and return note hits. |
| Read | Render Markdown and offer the original source for editing. | `read_note` retains line numbering and pagination. |
| Edit | Save Markdown source back to the same row. | `edit_note` continues to apply patches by `note_id`. |

The browser editor reads raw `notes.content` through the authenticated API. MCP line numbers, rendered HTML and editor-specific JSON never enter the saved Markdown. Preserve untouched syntax, including whitespace, code fences and unfamiliar extensions.

Use CodeMirror 6 for both live editing and source mode. Apply formatting as visual decorations over the same text. Switching modes must preserve selection and undo history without triggering a save. Opening and closing a document must leave its original bytes intact. Verify exact identifiers such as `user_id` through MCP search after integration.

Autosave shows pending, saved, failed and conflicting edits. Check the revision the browser loaded when saving, including changes made through MCP. If an assistant edits a note while the owner is typing, keep the local draft and show the newer server version for reconciliation. Apply the same protection to canvas edits.

## Canvas experience

Use `@excalidraw/excalidraw` for text, freehand drawing, shapes, arrows, groups, pasted images, pan, zoom and undo. A drawing has its own `drawing_id`, title, folder and timestamps. Reopening it restores editable elements, layout, bindings and images.

Drag a Markdown note onto a board to place a card linked by `note_id`. Opening the card takes the reader to the original note. Resolve its preview from the current note so later edits appear on refresh. Moving or removing the card only changes the board. Multiple boards can reference the same note.

## Rendered content within a drawing

Insert an image or paste source into a preview editor. For generated content, persist the format and original source with the element so the owner can reopen it, edit the source and regenerate the preview in place. Expose that source through `read_drawing` and keep it outside the drawing title index. Keep the last good preview and the draft if rendering fails.

| Input | Canvas behavior |
| --- | --- |
| CSV | Render a movable, resizable table by default. Preserve quoted commas, embedded newlines, empty cells and leading zeros. Allow an optional chart for compatible numeric data. |
| MathML | Render the equation locally as SVG using MathJax. |
| Mermaid | Keep a source-editable diagram. Offer conversion to independent Excalidraw shapes for supported diagrams, explaining that later shape edits do not update the source. |
| PlantUML | Use the official local JavaScript engine. Render a PNG in the browser and keep the original diagram source. |

[Excalidraw supports charts from pasted spreadsheet data](https://github.com/excalidraw/excalidraw#features). MimePad supplies the CSV table preview and source editor. A CSV table can live alongside a sketch without creating a separate document. Avoid remote rendering services so private document content stays local.

### Renderer implementation

The internal module at [frontend/src/drawings](../../frontend/src/drawings/index.ts) owns the Excalidraw adapter, note cards, thumbnails, scene packing and local renderers (`27685f0`). Its public API separates those operations from the browser session, persistence and navigation. The source checkout uses the upstream Excalidraw package unchanged.

[Official PlantUML](https://github.com/plantuml/plantuml/blob/master/PUBLISHING_NPM.md) replaced the limited sequence renderer at `604e90f`. The MIT distribution of `@plantuml/core` 1.2026.10 and its bundled Viz.js layout engine add about 4.3 MiB uncompressed with the upstream license. A sandboxed frame has no same-origin access and a restrictive content security policy. Tested sequence, class, activity and component diagrams. Local preprocessing and external includes are intentionally restricted. This browser integration requires neither a Java runtime nor a public rendering service. [See the supported inputs](../guide.md#drawing-inserts).

## SQLite storage and attachments

Keep all persistent document data in the configured `mimepad.sqlite3`. A consistent SQLite backup includes the images needed to restore every board. No separate attachment directory is required.

| Table | Responsibility |
| --- | --- |
| `notes` | Existing Markdown source and metadata. |
| `drawings` | Native Excalidraw scene JSON, including element IDs, file references, bindings and persistent scene settings. |
| `attachments` | Original bytes as a BLOB, unique SHA-256 digest, MIME type, byte count and creation time. |
| `drawing_attachments` | Map each pair of `drawing_id` and Excalidraw `fileId` to an attachment ID. |
| `note_attachments` | Associate Markdown notes with the attachments referenced in their source. |

When someone pastes a screenshot, the server hashes the bytes and reuses an existing attachment if the bytes match. Save the document and its attachment associations in one transaction. Keep image bytes out of scene JSON. Moving an image changes its coordinates without uploading the file again. On reopen, reconstruct Excalidraw's file collection from the saved mappings.

Pasting the same screenshot into a Markdown note inserts an ordinary image link such as `![Diagram](/api/attachments/42)`. Both documents share one stored copy. Existing Markdown links remain unchanged. Keep attachment references in sync with edits from either the browser or MCP.

Removing an image releases only that document's reference once its last use is gone. Retain unreferenced bytes for a recovery period before cleanup and recheck all references before deletion. The recovery period is 30 days. Preserve undo during an active editing session.

## Trash and retention

Keep Trash pinned above the account menu. Confirm moving a folder and all its active documents as one recoverable group. Show note and drawing counts and explain how to keep selected documents outside the group. Individually deleted documents keep their own deadlines.

Store the owner, deletion group and UTC deletion time transactionally in SQLite. Exclude trashed items from regular browsing, reads and search. Restore the group together within 30 days or permanently delete it sooner after explicit confirmation. Preserve referenced attachments throughout recovery.

Run a background cleanup on server startup and hourly thereafter. Use the server clock and a 30 × 24 hour deadline. Once due, hide the entry and reject restore even between runs. Process expired groups in bounded batches. Recheck owner, group and deadline in the deletion transaction so a restore or a later deletion cannot be overwritten by stale work. Retry failed batches on the next run. Release attachment references only for purged documents and retain any shared bytes still in use.

Test with a controlled clock just before and at expiry, after downtime, across users, with shared images, and across restore and repeated deletion.

## Machine-readable canvases

Search drawings by title only. Derive machine-readable MCP reads from the saved scene. The native scene remains authoritative. Keep canvas operations separate from existing Markdown tools and require the Notes grant for MCP access.

- A compact read exposes visible text, labels, element IDs, groups, linked note IDs, image references and explicit arrow connections. For example, report “Frontend → Backend” only when the arrow binds those elements. Preserve unbound endpoints as such.
- A structured read exposes geometry, styling and bindings for precise edits. Agents can create, search and edit canvases by stable IDs without rewriting unrelated elements.
- An authorized client can request image bytes separately. An image reference identifies the file. It does not describe the pixels or transcribe handwriting.

Exclude deleted elements from ordinary reads. After a save, MCP reads must reflect the updated board and search must reflect the updated title. Rendered board snapshots, OCR and automatic image descriptions are possible extensions.

## Base URL and MCP links

Set the top-level `base_url` to the origin users visit in their browsers. Keep `listen` independent so a reverse proxy can serve HTTPS while MimePad binds to loopback.

```toml
listen = "127.0.0.1:8467"
base_url = "https://mimepad.example.com"
```

Default new local installations to `http://127.0.0.1:8467`. Derive the OAuth resource by appending `/mcp`. If only the legacy `[oauth].resource` is configured, preserve it and use its origin for links. If both settings are present, require them to agree and report a clear configuration error on mismatch. Keep external issuer settings independent.

Include an absolute `url` alongside existing IDs and metadata in MCP create, read and edit results and individual search hits for notes and drawings. Both image upload tools and `read_image` return the stored attachment URL. Keep native MCP image content in `read_image`. Build links from the configured origin, never from request headers. Keep links inside stored Markdown relative so a host change does not require rewriting notes.

| MCP result | Example `url` |
| --- | --- |
| Note 42 | `https://mimepad.example.com/notes/42` |
| Drawing 12 | `https://mimepad.example.com/drawings/12` |
| Attachment 7 | `https://mimepad.example.com/api/attachments/7` |

## Delivery and access

Serve the app at `/` alongside `/mcp` on the existing Axum listener. Preserve OAuth discovery and existing issuer configurations. Require authenticated access to documents, search and attachments. A copied attachment URL alone grants no access. Browser sign-in uses local accounts. External introspection deployments retain MCP access and have no browser password login.

Follow the [Storybook-first workflow](../../AGENTS.md#storybook-first-frontend-development) for the production views. Bundle the compiled app, Excalidraw assets and fonts in the Rust binary for both Cargo installs and release downloads. Running MimePad needs no Node.js, Storybook server, frontend checkout or CDN.

## What success looks like

An owner upgrades an existing repository, opens a note written by an assistant and edits one paragraph. The assistant reads that change and patches a second paragraph. The owner creates another Markdown note, links both notes on a canvas and pastes the same screenshot into the board and a note. After restart, both notes remain editable as Markdown, the board retains its connections and the image loads from one stored copy. Removing the board's image leaves the note's image intact.
