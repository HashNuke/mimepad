# Changelog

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
