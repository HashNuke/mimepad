# MimePad

MimePad is a Laravel Rust MCP server for notes. Store Markdown text in SQLite. The public tools use flat folders. Use the database-generated integer `notes.id` as the public `note_id` for creation results, search hits, reads, and edits. Only operate on a notebook scoped to the authenticated user. Never accept a user ID from a tool caller.

## Git workflow

Commit completed project changes as part of each task.

## Storybook-first frontend development

- Build every frontend component and assembled page in Storybook first. Before changing the UI, review existing stories and identify the components, pages, states and user flows the change affects. Complete the views and interaction checks in Storybook before wiring them into the app.
- Keep one catalogue for shared controls, feature components and pages. Use `MimePad/shared/<Component>`, `MimePad/<Feature>/components/<Component>` and `MimePad/<Feature>/<Page>` for story titles.
- Maintain one canonical `*.stories.tsx` file per component or page. Preserve story IDs, reuse typed fixtures and add stories for distinct states. Use toolbar controls for themes and viewports. Extend existing components with reusable variants and review affected pages when shared controls change.

### Presentational views and containers

- Import the same production views into Storybook and the app. Compose pages from shared and feature views. Keep markup, styling and local interaction state in the views. Give each view typed display props and callbacks for user actions.
- Keep data fetching, persistence, navigation, permissions and business rules in app containers. For example, a note editor receives Markdown and an `onSave` callback. Its container loads the note by `note_id`, saves edits and passes saving or conflict states back to the view.
- Limit stories to fixtures, callbacks, decorators and interaction checks. Never duplicate production markup or styles in stories, build parallel mock screens or require a running MimePad server to render a story.

### Review and verification

- Cover applicable loading, empty, populated, error, validation, disabled and permission states. Exercise important transitions such as filtering notes, saving edits and retrying a failed save. Check that entered text survives failures and pending actions cannot be submitted twice.
- Run Storybook and its static build. Inspect affected stories in a browser on phone and desktop layouts in light and dark themes. Check keyboard navigation, visible focus, contrast, long content, overlays and accessible feedback for pending actions.
- Share links to affected stories and obtain design approval before integrating the views. Return material visual changes for review. After integration, verify the same flows in the running app with real data from a disposable test repository. Report any checks that could not run.

## Single-binary web UI

- Embed the complete production web app and its static assets in the Rust binary. Starting `mimepad` must serve the UI at `/` on the same Axum listener as `/mcp` by default. Preserve MCP and OAuth routes and require authentication for private data and actions.
- Include the built assets in the published crate and embed them in every release binary. Users must be able to install from crates.io and run the UI without Node.js, a separate frontend server, an external asset directory or a CDN. Keep Storybook and its fixtures out of the production bundle.
- Verify releases by starting the packaged binary from a clean directory under `tmp/` with disposable configuration and storage. Confirm the UI loads its assets and can read a test note without access to the frontend checkout.

## Canvas notes

- Use the `@excalidraw/excalidraw` React package for the canvas editor. Develop the production editor view in Storybook first and bundle its runtime assets, including fonts, in the Rust binary.
- Persist the native Excalidraw scene JSON and referenced image data in SQLite. Preserve element IDs, bindings and layout across edits. Verify that a saved canvas reopens with editable text, connected shapes and pasted images.
- Derive a machine-readable view for MCP and search from the saved scene. Include visible text, element IDs, groups, explicit connections and image references. Distinguish bound arrows from elements that merely appear close together. Test that edits update the derived view.

## Configuration and storage

Use `$XDG_CONFIG_HOME/mimepad/config.toml` when XDG_CONFIG_HOME is absolute. Otherwise use `$HOME/.config/mimepad/config.toml` on both Linux and macOS. The `repository_path` setting names the data directory and defaults to `$HOME/.mimepad` for new installations. Initialize an empty `mimepad.sqlite3` there from `src/schema.sql`. Use SQLite exclusively for notes. Keep notes and OAuth credentials in separate tables. Run tests against disposable directories under the project's gitignored `tmp/`.

## Authorization

Protect the HTTP MCP endpoint using OAuth and RFC 9728 resource discovery. Built-in authorization accepts public HTTPS client ID metadata documents, validates client identity and callback, and requires explicit user approval, S256 PKCE, and hashed opaque credentials. Store salted Argon2id hashes in SQLite. Import the old TOML owner hash on upgrade. Only the owner can authorize host agents. Existing deployments may use an external issuer with token introspection in single-owner mode. See the [MCP authorization specification](https://modelcontextprotocol.io/specification/latest/basic/authorization).

## Database migrations

Keep `src/schema.sql` as the v7 bootstrap. Add forward-only Laravel migrations in `database/migrations/`. Preserve released migrations and advance the SQLite compatibility version when an older binary would misinterpret the data. Test new and upgraded databases, retries, and account isolation.
