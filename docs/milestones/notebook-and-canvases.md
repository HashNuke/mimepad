# Milestone: Markdown notebook and Excalidraw canvases

**Design review pending.** [Browse the Storybook designs and interaction checks](notebook-storybook.md). Record the approved scope and revision here before integration.

**Proposed scope.** Open MimePad in a browser to read and edit the same Markdown notes that assistants use through MCP. Choose **New note** to write Markdown or **New drawing** to arrange text, images, drawings and links to notes on an infinite board. All document types live in the existing flat folders and appear together in browser search.

## Document types and proposed MCP tools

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

The Storybook trial uses CodeMirror 6 for both live editing and source mode. Apply formatting as visual decorations over the same text. Switching modes must preserve selection and undo history without triggering a save. Opening and closing a document must leave its original bytes intact. Verify exact identifiers such as `user_id` through MCP search after integration.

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
| PlantUML | Render locally as an image. Verify browser renderer coverage, licensing and bundle size before selecting the implementation. |

[Excalidraw supports charts from pasted spreadsheet data](https://github.com/excalidraw/excalidraw#features). MimePad supplies the CSV table preview and source editor. A CSV table can live alongside a sketch without creating a separate document. Avoid remote rendering services so private document content stays local.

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

Removing an image releases only that document's reference once its last use is gone. Retain unreferenced bytes for a recovery period before cleanup and recheck all references before deletion. Thirty days is a proposed default. Preserve undo during an active editing session.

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

Include an absolute `url` alongside existing IDs and metadata in MCP create, read and edit results and individual search hits for notes and drawings. Both image upload tools also return the stored attachment URL. Keep native MCP image content in `read_image`. Build links from the configured origin, never from request headers. Keep links inside stored Markdown relative so a host change does not require rewriting notes.

| MCP result | Example `url` |
| --- | --- |
| Note 42 | `https://mimepad.example.com/notes/42` |
| Drawing 12 | `https://mimepad.example.com/drawings/12` |
| Attachment 7 | `https://mimepad.example.com/api/attachments/7` |

## Delivery and access

Serve the app at `/` alongside `/mcp` on the existing Axum listener. Preserve OAuth discovery and existing issuer configurations. Require authenticated access to documents, search and attachments. A copied attachment URL alone grants no access.

Follow the [Storybook-first workflow](../../AGENTS.md#storybook-first-frontend-development) for the production views. Bundle the compiled app, Excalidraw assets and fonts in the Rust binary for both Cargo installs and release downloads. Running MimePad needs no Node.js, Storybook server, frontend checkout or CDN.

## What success looks like

An owner upgrades an existing repository, opens a note written by an assistant and edits one paragraph. The assistant reads that change and patches a second paragraph. The owner creates another Markdown note, links both notes on a canvas and pastes the same screenshot into the board and a note. After restart, both notes remain editable as Markdown, the board retains its connections and the image loads from one stored copy. Removing the board's image leaves the note's image intact.
