# Notebook design review

**Approved for integration at `3c7a365`.** This is the first Storybook catalogue for the [notebook milestone](notebook-and-canvases.md). Use the [implementation checklist and checkpoints](notebook-and-canvases.md#implementation-tasks-and-checkpoints) to track delivery and record design approval. This page describes the interactive preview.

Start Storybook locally from the repository root.

```sh
cd frontend
npm ci
npm run storybook
```

Open [the notebook](http://localhost:6006/?path=/story/mimepad-notebook-workspace--reading). Click **Sync architecture** in the note to edit the drawing, then select **Offline sync strategy** to return. Click anywhere in an editable note to type. Try **Source** or **New**. Switch themes in the toolbar and narrow the viewport to check phone navigation.

## What works in the preview

- The workspace uses fictional documents and a local session. Edits reset on reload. Sign-in, permissions, favorites, saving, retry and conflict resolution are demonstrations. No request goes to a running MimePad server.
- Markdown editing and the Excalidraw board are interactive. The workspace and Local Previews story use the bundled renderers for CSV tables and bar charts, MathML, Mermaid and PlantUML. The individual static examples use fixed outputs. The linked note and inline thumbnail illustrate the design without live synchronization.
- The workspace fixture supplies navigation and data to the reusable views. Run `npm run typecheck` and `npm run build-storybook` from `frontend/` to verify the catalogue.

## Document and folder actions

Right-click a row, press Shift+F10 on a focused row, or tap its ellipsis. Actions apply to that row even when another document is open.

- Open, favorite, rename, move, duplicate or delete a note or drawing. Confirm before deleting. Copies get their own document IDs.
- Create a note or drawing in a folder, rename the folder, or pick one of six theme colors. Renaming retains the color and updates the documents in the folder.
- In the header, the star, source toggle and expand control follow the save indicator. The **Heading** menu in the formatting row offers Paragraph and Heading 1–6. Hover, focus or tap the edited date for the creation date.
- Pasted and selected images use the same asynchronous upload callback. The fixture keeps files in browser memory and returns sample attachment paths. The running app uses authenticated uploads and stores the bytes in SQLite.

## Search

Match notes by title or full Markdown body and drawings by title alone. A folder name or drawing description alone cannot produce a hit. For an unmatched query, show the query with **No results** and a clear action.

## Trash

Trash stays above the account menu while folders scroll. The count includes one entry per deleted folder, even when it contains several documents. Deleting a folder shows how many notes and drawings will move with it. Move anything you want to keep active to another folder before confirming.

Restore brings back a folder with its color and contents. If the name is taken, the restored folder gets a numeric suffix. Restoring a single document recreates its original folder if needed. Trash shows the time remaining in the 30-day recovery window. Deleting permanently before then requires separate confirmation.

The workspace keeps these changes in memory until reload. The running app stores Trash per user in SQLite and excludes trashed documents from active collections and search.

## CodeMirror 6 editor

The editable note title lives in the top bar. The formatting controls occupy a fixed second row while the document scrolls. A heading inside the document belongs to the Markdown itself.

Choose **New note** inside a folder to start writing immediately. From a collection, choose a folder and leave the title blank for automatic naming. The first line supplies up to 100 characters of title text, omitting a leading Markdown heading marker. Click the title and press Enter or click away to override it. Escape cancels the rename. Existing notes keep their saved titles.

1. Open [Edit](http://localhost:6006/iframe.html?id=mimepad-notebook-workspace--editing&viewMode=story). Type `## Heading` or `**strong**` and move the caret away to hide the markers. Click a task to toggle it. The editor previews local images and drawings. Click a table cell to edit its Markdown and move the caret outside the table to preview it again. Wide tables scroll horizontally. Footnotes and unfamiliar syntax remain editable as source.
2. Choose **Source** to see all markup in the same editor. Switch back to **Live preview**, then undo. Both views share the selection, document and undo history. Users with read-only access see the rendered note without editing controls.
3. Try [Preserve Markdown](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--preserve-markdown). It checks that editing a phrase preserves surrounding frontmatter, underscores, whitespace, mixed line endings, a table and a footnote.
4. Open the account menu, choose **Settings**, search for a city or GMT offset, and save. The demo updates times for this session. Use the toolbar to switch the MimePad interface between English and Spanish.

The editor uses CodeMirror’s state, view, language, Markdown and command packages directly. CSS Modules handle component layouts and animations. Shared controls and theme tokens keep the reader and editor consistent. Storybook uses the same localization provider as the views. The searchable time zone picker uses Base UI and `@vvo/tzdb`.

## All stories

### Notebook / Workspace

- [Reading](http://localhost:6006/?path=/story/mimepad-notebook-workspace--reading)
- [Editing](http://localhost:6006/?path=/story/mimepad-notebook-workspace--editing)
- [Source](http://localhost:6006/?path=/story/mimepad-notebook-workspace--source)
- [Drawing](http://localhost:6006/?path=/story/mimepad-notebook-workspace--drawing)
- [Insert Table](http://localhost:6006/?path=/story/mimepad-notebook-workspace--insert-table)
- [Search](http://localhost:6006/?path=/story/mimepad-notebook-workspace--search)
- [Note Body Search](http://localhost:6006/?path=/story/mimepad-notebook-workspace--note-body-search)
- [No Matches](http://localhost:6006/?path=/story/mimepad-notebook-workspace--no-matches)
- [Mobile Folders](http://localhost:6006/?path=/story/mimepad-notebook-workspace--mobile-folders)
- [Empty](http://localhost:6006/?path=/story/mimepad-notebook-workspace--empty)
- [Loading](http://localhost:6006/?path=/story/mimepad-notebook-workspace--loading)
- [Refreshing](http://localhost:6006/?path=/story/mimepad-notebook-workspace--refreshing)
- [Offline](http://localhost:6006/?path=/story/mimepad-notebook-workspace--offline)
- [Save Failed](http://localhost:6006/?path=/story/mimepad-notebook-workspace--save-failed)
- [Conflict](http://localhost:6006/?path=/story/mimepad-notebook-workspace--conflict)
- [Compare Versions](http://localhost:6006/?path=/story/mimepad-notebook-workspace--compare-versions)
- [Read Only](http://localhost:6006/?path=/story/mimepad-notebook-workspace--read-only)
- [Retry Save](http://localhost:6006/?path=/story/mimepad-notebook-workspace--retry-save)
- [Find Drawing](http://localhost:6006/?path=/story/mimepad-notebook-workspace--find-drawing)
- [New Note](http://localhost:6006/?path=/story/mimepad-notebook-workspace--new-note)
- [Focus Document](http://localhost:6006/?path=/story/mimepad-notebook-workspace--focus-document)
- [First Line Title](http://localhost:6006/?path=/story/mimepad-notebook-workspace--first-line-title)
- [Settings](http://localhost:6006/?path=/story/mimepad-notebook-workspace--settings)
- [Account Menu](http://localhost:6006/?path=/story/mimepad-notebook-workspace--account-menu)
- [Time Zone](http://localhost:6006/?path=/story/mimepad-notebook-workspace--time-zone)
- [Document Menu](http://localhost:6006/?path=/story/mimepad-notebook-workspace--document-menu)
- [Folder Menu](http://localhost:6006/?path=/story/mimepad-notebook-workspace--folder-menu)
- [Move Document](http://localhost:6006/?path=/story/mimepad-notebook-workspace--move-document)
- [Delete Document](http://localhost:6006/?path=/story/mimepad-notebook-workspace--delete-document)
- [Delete Folder](http://localhost:6006/?path=/story/mimepad-notebook-workspace--delete-folder)
- [Trash](http://localhost:6006/?path=/story/mimepad-notebook-workspace--trash)
- [Empty Trash](http://localhost:6006/?path=/story/mimepad-notebook-workspace--empty-trash)
- [Mixed Items](http://localhost:6006/?path=/story/mimepad-notebook-components-trash--mixed-items)
- [Restore Folder](http://localhost:6006/?path=/story/mimepad-notebook-workspace--restore-folder)
- [Permanent Delete](http://localhost:6006/?path=/story/mimepad-notebook-workspace--permanent-delete)
- [Rename Folder](http://localhost:6006/?path=/story/mimepad-notebook-workspace--rename-folder)
- [Headings](http://localhost:6006/?path=/story/mimepad-notebook-workspace--headings)
- [Created Date](http://localhost:6006/?path=/story/mimepad-notebook-workspace--created-date)
- [Empty Folder Menu](http://localhost:6006/?path=/story/mimepad-notebook-workspace--empty-folder-menu)
- [Folder Color](http://localhost:6006/?path=/story/mimepad-notebook-workspace--folder-color)
- [Restore Name Collision](http://localhost:6006/?path=/story/mimepad-notebook-workspace--restore-name-collision)

### Account / Settings

- [Appearance](http://localhost:6006/?path=/story/mimepad-account-settings--appearance)
- [Time Zone](http://localhost:6006/?path=/story/mimepad-account-settings--time-zone)
- [Saving](http://localhost:6006/?path=/story/mimepad-account-settings--saving)
- [Failed](http://localhost:6006/?path=/story/mimepad-account-settings--failed)

### Account / SignIn

The card, heading, fields and submit button stay in place across all three states. Progress appears in the button. The translated error reserves its wrapped height below the button. The interaction check compares the actual element bounds after fonts load.

- [Default](http://localhost:6006/?path=/story/mimepad-account-signin--default)
- [Pending](http://localhost:6006/?path=/story/mimepad-account-signin--pending)
- [Rejected](http://localhost:6006/?path=/story/mimepad-account-signin--rejected)
- [Stable Layout](http://localhost:6006/?path=/story/mimepad-account-signin--stable-layout)

### Drawings / Board

- [Blank](http://localhost:6006/?path=/story/mimepad-drawings-board--blank)
- [Diagram](http://localhost:6006/?path=/story/mimepad-drawings-board--diagram)
- [Read Only](http://localhost:6006/?path=/story/mimepad-drawings-board--read-only)
- [Linked Note](http://localhost:6006/?path=/story/mimepad-drawings-board--linked-note)

### Drawings / components / InsertSource

- [PlantUML Diagrams](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--plant-uml-diagrams)
- [Local Previews](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--local-previews)
- [Choose Format](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--choose-format)
- [Update Selection](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--update-selection)
- [Rendering](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--rendering)
- [Table](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--table)
- [Invalid Table](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--invalid-table)
- [Empty](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--empty)
- [Math ML](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--math-ml)
- [Mermaid](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--mermaid)
- [Plant UML](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--plant-uml)
- [Render Failed](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--render-failed)

### Notebook / components / MarkdownEditor

- [Live](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--live)
- [Tables](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--tables)
- [Short rows](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--short-rows)
- [Source](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--source)
- [Empty](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--empty)
- [Preserve Markdown](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--preserve-markdown)
- [Toggle Task](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--toggle-task)
- [Replace Heading](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--replace-heading)
- [Uploading Image](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--uploading-image)
- [Retry Image](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--retry-image)
- [Upload Failed](http://localhost:6006/?path=/story/mimepad-notebook-components-markdowneditor--upload-failed)

### Notebook / components / Note

- [Article](http://localhost:6006/?path=/story/mimepad-notebook-components-note--article)
- [Long Title](http://localhost:6006/?path=/story/mimepad-notebook-components-note--long-title)
- [Source Preserved](http://localhost:6006/?path=/story/mimepad-notebook-components-note--source-preserved)

### shared / SaveStatus

- [Saved](http://localhost:6006/?path=/story/mimepad-shared-savestatus--saved)
- [Saving](http://localhost:6006/?path=/story/mimepad-shared-savestatus--saving)
- [Conflict](http://localhost:6006/?path=/story/mimepad-shared-savestatus--conflict)
- [Read Only](http://localhost:6006/?path=/story/mimepad-shared-savestatus--read-only)
