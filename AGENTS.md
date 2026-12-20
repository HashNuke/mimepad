# MimePad

MimePad is a Laravel Rust MCP server for notes. Store Markdown text in SQLite. The public tools use flat folders. Use the database-generated integer `notes.id` as the public `note_id` for creation results, search hits, reads, and edits. Only operate on a notebook scoped to the authenticated user. Never accept a user ID from a tool caller.

## Documentation

Keep `docs/` for user-facing guides. Store implementation plans in `~/notes/mimepad/milestones/` and track their order and acceptance in `~/notes/mimepad/milestones/index.md`. Follow `~/notes/AGENTS.md` and use `~/notes/bin/create-labnotes mimepad "<task name>"` for timestamped checkpoints in `~/notes/mimepad/labnotes/`. Commit these records in the notes repository separately from the project. Keep public documentation usable without the notes checkout.

## Git workflow

Commit completed changes in small, independently reviewed chunks.

## Testing and review

- Follow test-driven development for features and fixes. Start with a focused test that fails for the intended reason. Make it pass, refactor and rerun the relevant suites. Use Storybook interaction tests for UI behavior.
- Before committing, have Astra review the changes at xhigh reasoning effort. Address findings, rerun affected checks and request another review for material revisions. Report any unavailable review or unresolved finding explicitly.

## Storybook-first frontend development

- Build every frontend component and assembled page in Storybook first. Use one project-wide catalogue as the UI source of truth across milestones. Keep the design system, shared controls, feature components and pages together.
- Use `MimePad/shared/<Component>`, `MimePad/<Feature>/components/<Component>` and `MimePad/<Feature>/<Page>` for story titles.
- Maintain one canonical `*.stories.tsx` file per component or page. Update stories in place, preserve story IDs, reuse typed fixtures and add stories for distinct states. Never fork a page by milestone, theme or viewport.
- Grow the design system as features need it. Extend existing components with reusable variants first. When extracting shared behavior, migrate all consumers in the same change. Review shared stories alongside affected pages and user flows.

### Presentational views and containers

- Import the same production views into Storybook and the app. Compose pages from shared and feature views. Keep markup, styling and local interaction state in the views. Give each view typed display props and callbacks for user actions.
- Keep data fetching, persistence, navigation, permissions and business rules in app containers. For example, a note editor receives Markdown and an `onSave` callback. Its container loads the note by `note_id`, saves edits and passes saving or conflict states back to the view.
- Keep the app shell independent of feature workflows. Pass it localized navigation labels and the actions the current user is authorized to take.
- Limit stories to typed fixtures, callbacks, decorators and interaction checks. Never duplicate production markup or styles in stories, build parallel mock screens or require a running MimePad server to render a story.

### Storybook approval for every milestone

- Read the milestone and audit the catalogue before implementation. Map each affected page, component and user flow to existing stories and identify gaps. Complete the milestone's views and interaction checks in Storybook before wiring production containers, backend logic, database changes or integrations.
- Cover applicable loading, empty, populated, success, error, validation, disabled and permission states. Show intermediate states during refreshes, filtering, pagination and submissions. Exercise saving edits and retrying a failed save.
- Use shared loading skeletons that match the affected layout. Preserve entered values and keep unaffected controls usable. Prevent duplicate submissions and clear pending states on success, failure or cancellation.
- Use production localization and formatting. Announce loading status, mark busy regions, hide decorative placeholders from assistive technology and respect reduced motion.
- Support light and dark themes for every page and component. Default to light regardless of operating system settings. Use the Storybook toolbar to review both themes on phone and desktop. Check keyboard navigation, visible focus, contrast, long text and overlays.
- Run `npm run storybook` and `npm run build-storybook` from the directory containing the frontend package scripts. Share links to every affected story and wait for explicit user design approval before integration. Record the approved scope and revision in the relevant document under `~/notes/mimepad/milestones/`. Return material UI changes for approval.
- For milestones with no visible changes, document that finding and confirm scope with the user at the same checkpoint. Keep design approval separate from implementation acceptance and verification of the running app.

### UI and browser verification

- Inspect every UI change in a rendered browser. Source review and automated tests alone are insufficient. After integration, verify the same flows in the running app using a disposable repository under `tmp/`.
- Use `agent-browser` with headless Chrome for visual fidelity, layout, CSS, responsive behavior, accessibility, interactions and browser APIs. Use Lightpanda for faster DOM, content, navigation or basic interaction checks when Chromium rendering is unnecessary.
- Cover the relevant viewport sizes and important states in a focused inspection pass. If the app cannot run or browser inspection is blocked, report exactly which checks could not run.

## Single-binary web UI

- Embed the complete production web app and its static assets in the Rust binary. Starting `mimepad` must serve the UI at `/` on the same Axum listener as `/mcp` by default. Preserve MCP and OAuth routes and require authentication for private data and actions.
- Include the built assets in the published crate and embed them in every release binary. Users must be able to install from crates.io and run the UI without Node.js, a separate frontend server, an external asset directory or a CDN. Keep Storybook and its fixtures out of the production bundle.
- Verify releases by starting the packaged binary from a clean directory under `tmp/` with disposable configuration and storage. Confirm the UI loads its assets and can read a test note without access to the frontend checkout.

## Canvas notes

Maintain drawing extensions in the internal TypeScript module `frontend/src/drawings/`. Import them through its `index.ts` public API. Keep Excalidraw element operations and local rendering there. The application supplies authorized documents, navigation, session handling, uploads and persistence through containers. Keep upstream Excalidraw unmodified.

- Use the `@excalidraw/excalidraw` React package for the canvas editor. Develop the production editor view in Storybook first and bundle its runtime assets, including fonts, in the Rust binary.
- Persist the native Excalidraw scene JSON and referenced image data in SQLite. Preserve element IDs, bindings and layout across edits. Verify that a saved canvas reopens with editable text, connected shapes and pasted images.
- Search notes by title and Markdown body. Search drawings by title only. Derive a machine-readable view for MCP reads from the saved scene. Include visible text, element IDs, groups, explicit connections and image references. Distinguish bound arrows from elements that merely appear close together. Test that edits update the derived view.

## Configuration and storage

Use `$XDG_CONFIG_HOME/mimepad/config.toml` when XDG_CONFIG_HOME is absolute. Otherwise use `$HOME/.config/mimepad/config.toml` on both Linux and macOS. The `repository_path` setting names the data directory and defaults to `$HOME/.mimepad` for new installations. Initialize an empty `mimepad.sqlite3` there from `src/schema.sql`. Use SQLite exclusively for notes. Keep notes and OAuth credentials in separate tables. Run tests against disposable directories under the project's gitignored `tmp/`.

## Authorization

Protect the HTTP MCP endpoint using OAuth and RFC 9728 resource discovery. Built-in authorization accepts public HTTPS client ID metadata documents, validates client identity and callback, and requires explicit user approval, S256 PKCE, and hashed opaque credentials. Store salted Argon2id hashes in SQLite. Import the old TOML owner hash on upgrade. Only the owner can authorize host agents. Existing deployments may use an external issuer with token introspection in single-owner mode. See the [MCP authorization specification](https://modelcontextprotocol.io/specification/latest/basic/authorization).

## Backend architecture

Use Controller–Service–Repository for backend features. HTTP controllers and MCP handlers authenticate callers, decode transport inputs and map responses. Share application services across transports for validation, authorization, business rules and transaction boundaries. Keep SQL, persistence and owner-scoped queries in repositories. Test each boundary and exercise the complete flow with disposable SQLite databases.

### Shared application actions

- Keep web controllers and MCP handlers thin. Authenticate and decode transport inputs, call the same application service for the same action, then translate the result. Never call one transport from the other or duplicate its workflow.
- Put authorization, business rules and the transaction boundary in the application service. For example, a Markdown patch and a full browser save must share the revision check, write and attachment reconciliation in one transaction. Pass the authenticated scope and transaction to repositories.
- Keep Laravel models, database queries and persistence details in repositories. Use typed Laravel models for entity reads and Laravel database queries for projections, joins and conditional writes. Keep the SQLite driver behind Laravel. Do not start a second connection for work that belongs to the current transaction.
- Test both transports against the shared action. For model changes that could introduce redundant reads, check query counts with representative data. Reuse current, authorized data within the same transaction and scope instead of reloading it to hydrate a model. Fetch related records in batches and avoid queries inside per-record loops.

## Secure implementation

- Bind all runtime SQL values as parameters. Never splice input into SQL. Use static queries or select identifiers and sort directions from a closed set of trusted constants.
- Verify ownership on every operation, including references and background jobs. Test cross-account isolation and literal handling of punctuation in stored and searched text. Keep credentials and document contents out of logs.

## Database migrations

Keep `src/schema.sql` as the v7 bootstrap. Add forward-only Laravel migrations in `database/migrations/`. Preserve released migrations and advance the SQLite compatibility version when an older binary would misinterpret the data. Test new and upgraded databases, retries, and account isolation.
