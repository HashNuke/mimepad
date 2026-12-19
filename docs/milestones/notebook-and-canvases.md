# Milestone: Markdown notebook and Excalidraw canvases

**Proposed scope.** Open MimePad in a browser to read and edit the same Markdown notes that assistants use through MCP. Choose **New note** to write Markdown or **New canvas** to arrange text, images, drawings and links to notes on an infinite board. Both document types live in the existing flat folders and appear together in browser search.

## Markdown stays Markdown

Existing notes are available immediately after upgrade. Preserve every row in `notes`, including its integer `id`, folder, title, exact Markdown source and timestamps. Adding canvas support requires no conversion of existing content. Opening, previewing or closing a note without edits must leave the stored bytes and timestamps untouched.

| Operation | Browser | Existing MCP contract |
| --- | --- | --- |
| Create | Write a Markdown note in a folder and open it at a stable URL. | `create_note` returns the database-generated `note_id`. |
| Find | Browse by folder or search across notes and canvases. Label each result by type. | `grep_notes` continues to search Markdown and return note hits. |
| Read | Render Markdown and offer the original source for editing. | `read_note` retains line numbering and pagination. |
| Edit | Save Markdown source back to the same row. | `edit_note` continues to apply patches by `note_id`. |

The browser editor reads raw `notes.content` through the authenticated API. MCP line numbers, rendered HTML and editor-specific JSON never enter the saved Markdown. Preserve untouched syntax, including whitespace, code fences and unfamiliar extensions.

Autosave shows pending, saved, failed and conflicting edits. Check the revision the browser loaded when saving, including changes made through MCP. If an assistant edits a note while the owner is typing, keep the local draft and show the newer server version for reconciliation. Apply the same protection to canvas edits.

## Canvas experience

Use `@excalidraw/excalidraw` for text, freehand drawing, shapes, arrows, groups, pasted images, pan, zoom and undo. A canvas has its own `canvas_id`, title, folder and timestamps. Reopening it restores editable elements, layout, bindings and images.

Drag a Markdown note onto a board to place a card linked by `note_id`. Opening the card takes the reader to the original note. Resolve its preview from the current note so later edits appear on refresh. Moving or removing the card only changes the board. Multiple boards can reference the same note.

## SQLite storage and attachments

Keep all persistent document data in the configured `mimepad.sqlite3`. A consistent SQLite backup includes the images needed to restore every board. No separate attachment directory is required.

| Table | Responsibility |
| --- | --- |
| `notes` | Existing Markdown source and metadata. |
| `canvases` | Native Excalidraw scene JSON, including element IDs, file references, bindings and persistent scene settings. |
| `attachments` | Original bytes as a BLOB, unique SHA-256 digest, MIME type, byte count and creation time. |
| `canvas_attachments` | Map each pair of `canvas_id` and Excalidraw `fileId` to an attachment ID. |
| `note_attachments` | Associate Markdown notes with the attachments referenced in their source. |

When someone pastes a screenshot, the server hashes the bytes and reuses an existing attachment if the bytes match. Save the document and its attachment associations in one transaction. Keep image bytes out of scene JSON. Moving an image changes its coordinates without uploading the file again. On reopen, reconstruct Excalidraw's file collection from the saved mappings.

Pasting the same screenshot into a Markdown note inserts an ordinary image link such as `![Diagram](/api/attachments/42)`. Both documents share one stored copy. Existing Markdown links remain unchanged. Keep attachment references in sync with edits from either the browser or MCP.

Removing an image releases only that document's reference once its last use is gone. Retain unreferenced bytes for a recovery period before cleanup and recheck all references before deletion. Thirty days is a proposed default. Preserve undo during an active editing session.

## Machine-readable canvases

Derive search results and MCP responses from the saved scene. The native scene remains authoritative. Keep canvas operations separate from existing Markdown tools and require the Notes grant for MCP access.

- A compact read exposes visible text, labels, element IDs, groups, linked note IDs, image references and explicit arrow connections. For example, report “Frontend → Backend” only when the arrow binds those elements. Preserve unbound endpoints as such.
- A structured read exposes geometry, styling and bindings for precise edits. Agents can create, search and edit canvases by stable IDs without rewriting unrelated elements.
- An authorized client can request image bytes separately. An image reference identifies the file. It does not describe the pixels or transcribe handwriting.

Exclude deleted elements from search and ordinary reads. After a save, browser search and MCP reads must agree with the updated board. Rendered board snapshots, OCR and automatic image descriptions are possible extensions.

## Delivery and access

Serve the app at `/` alongside `/mcp` on the existing Axum listener. Preserve OAuth discovery and existing issuer configurations. Require authenticated access to documents, search and attachments. A copied attachment URL alone grants no access.

Follow the [Storybook-first workflow](../../AGENTS.md#storybook-first-frontend-development) for the production views. Bundle the compiled app, Excalidraw assets and fonts in the Rust binary for both Cargo installs and release downloads. Running MimePad needs no Node.js, Storybook server, frontend checkout or CDN.

## What success looks like

An owner upgrades an existing repository, opens a note written by an assistant and edits one paragraph. The assistant reads that change and patches a second paragraph. The owner creates another Markdown note, links both notes on a canvas and pastes the same screenshot into the board and a note. After restart, both notes remain editable as Markdown, the board retains its connections and the image loads from one stored copy. Removing the board's image leaves the note's image intact.
