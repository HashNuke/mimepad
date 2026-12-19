# Notebook design review

**Awaiting design approval.** This is the first Storybook catalogue for the [notebook milestone](notebook-and-canvases.md). Record the approved revision and scope in the milestone before connecting the views to MimePad.

Start Storybook locally from the repository root.

```sh
cd frontend
npm ci
npm run storybook
```

Open [the reader](http://localhost:6006/?path=/story/mimepad-notebook-workspace--reading). Click **Sync architecture** in the note to edit the drawing, then select **Offline sync strategy** to return. Try **Edit**, **Read**, and **New**. Switch themes in the toolbar and narrow the viewport to check phone navigation.

## What works in the preview

- The workspace uses fictional documents and a local session. Edits reset on reload. Sign-in, permissions, favorites, saving, retry and conflict resolution are demonstrations. No request goes to a running MimePad server.
- Markdown editing and the Excalidraw board are interactive. CSV previews use the entered data and insert aligned text. MathML, Mermaid and PlantUML show fixed sample outputs. The linked note and inline thumbnail illustrate the design without live synchronization.
- The workspace fixture supplies navigation and data to the reusable views. Run `npm run typecheck` and `npm run build-storybook` from `frontend/` to verify the catalogue.

## All stories

### Notebook / Workspace

- [Reading](http://localhost:6006/?path=/story/mimepad-notebook-workspace--reading)
- [Editing](http://localhost:6006/?path=/story/mimepad-notebook-workspace--editing)
- [Drawing](http://localhost:6006/?path=/story/mimepad-notebook-workspace--drawing)
- [Insert Table](http://localhost:6006/?path=/story/mimepad-notebook-workspace--insert-table)
- [Search](http://localhost:6006/?path=/story/mimepad-notebook-workspace--search)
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

### Notebook / components / Note

- [Article](http://localhost:6006/?path=/story/mimepad-notebook-components-note--article)
- [Long Title](http://localhost:6006/?path=/story/mimepad-notebook-components-note--long-title)

### Drawings / components / InsertSource

- [Table](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--table)
- [Invalid Table](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--invalid-table)
- [Empty](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--empty)
- [Math ML](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--math-ml)
- [Mermaid](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--mermaid)
- [Plant UML](http://localhost:6006/?path=/story/mimepad-drawings-components-insertsource--plant-uml)

### Drawings / Board

- [Blank](http://localhost:6006/?path=/story/mimepad-drawings-board--blank)
- [Diagram](http://localhost:6006/?path=/story/mimepad-drawings-board--diagram)
- [Read Only](http://localhost:6006/?path=/story/mimepad-drawings-board--read-only)
- [Linked Note](http://localhost:6006/?path=/story/mimepad-drawings-board--linked-note)

### Account / SignIn

- [Default](http://localhost:6006/?path=/story/mimepad-account-signin--default)
- [Pending](http://localhost:6006/?path=/story/mimepad-account-signin--pending)
- [Rejected](http://localhost:6006/?path=/story/mimepad-account-signin--rejected)

### shared / SaveStatus

- [Saved](http://localhost:6006/?path=/story/mimepad-shared-savestatus--saved)
- [Saving](http://localhost:6006/?path=/story/mimepad-shared-savestatus--saving)
- [Conflict](http://localhost:6006/?path=/story/mimepad-shared-savestatus--conflict)
- [Read Only](http://localhost:6006/?path=/story/mimepad-shared-savestatus--read-only)
