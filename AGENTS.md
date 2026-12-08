# MimePad

MimePad is a Rust MCP server for notes. Store Markdown text in SQLite. The public tools use flat folders. Use the database-generated integer `notes.id` as the public `note_id` for creation results, search hits, reads, and edits.

## Git workflow

Commit completed project changes as part of each task.

## Configuration and storage

Use `$XDG_CONFIG_HOME/mimepad/config.toml` when XDG_CONFIG_HOME is absolute. Otherwise use `$HOME/.config/mimepad/config.toml` on both Linux and macOS. The `repository_path` setting names the data directory and defaults to `$HOME/.mimepad` for new installations. Initialize an empty `mimepad.sqlite3` there from `src/schema.sql`. Use SQLite exclusively for notes. Keep notes and OAuth credentials in separate tables. Run tests against disposable directories under the project's gitignored `tmp/`.

## Authorization

Protect the HTTP MCP endpoint using OAuth and RFC 9728 resource discovery. Built-in authorization accepts public HTTPS client ID metadata documents, validates client identity and callback, and requires explicit owner approval, S256 PKCE, and hashed opaque credentials. Store the salted Argon2id owner password hash under `[oauth]` in the same TOML configuration. Existing deployments may use an external issuer with token introspection. See the [MCP authorization specification](https://modelcontextprotocol.io/specification/latest/basic/authorization).
