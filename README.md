# MimePad

[![CI on main](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/HashNuke/mimepad)](https://github.com/HashNuke/mimepad/releases/latest)

Give your AI assistant a notebook it can use across chats and a way to send work to your local coding agents. MimePad is a self-hosted MCP server. You choose which clients can access **Notes**, **Agents**, or both.

- **Notes** — Save decisions in Markdown, find them in a later conversation, and update them as your project changes. Your notes live in SQLite on your machine.
- **Agents** — Ask Codex or OpenCode to work in one of your checkouts. Check its progress from chat, steer it while it works, or queue the next task.

> “Find my note about the flaky checkout test and ask Codex to investigate it in the shop project.”

## Install and connect

Copy this prompt into your coding agent to have it install MimePad and run it as a background service on your machine.

```text
Download mimepad from https://github.com/HashNuke/mimepad and set it up in this machine as a background service. Use Caddy to expose it to the world ONLY if the user confirms it.
```

### Manual setup

1. Install MimePad from [crates.io](https://crates.io/crates/mimepad) with Cargo:

   ```sh
   cargo install --locked mimepad
   ```

   Prebuilt binaries are also available for **Linux x86-64** and **macOS Apple Silicon**. Extract the archive and put the `mimepad` executable on your PATH. [GitHub Releases](https://github.com/HashNuke/mimepad/releases/latest)

2. Run the setup wizard, set your owner password, and start the server:

   ```sh
   mimepad init
   mimepad password
   mimepad
   ```

   The defaults use `~/projects` for checkouts and `~/.mimepad` for data.

   Upgrading an existing installation? [Back up the database and config before first startup](docs/guide.md#accounts-and-upgrades). The Laravel Rust build migrates existing notes to the owner account. With built-in OAuth, `mimepad add-user alice` creates a separate notebook with private folders.

3. Add `http://127.0.0.1:8467/mcp` to an OAuth-capable MCP client on the same machine. Approve **Notes** and try: *“Save a note titled First run in my work folder.”* For ChatGPT, use a reachable HTTPS URL. [Connection and agent setup guide](docs/guide.md)

## Open the browser notebook (unreleased)

The notebook and the drawing and image tools below require a [source build](docs/guide.md#building-the-browser-notebook) from this branch.

With built-in authentication, visit [the local server](http://127.0.0.1:8467/) and sign in with your MimePad username and password. Choose **New** to create a Markdown note or an Excalidraw drawing. Browser and MCP edits use the same SQLite database. The executable includes the editor and its fonts. See the [notebook guide](docs/guide.md#browser-notebook) for hosting, attachments and backups.

## Tools your assistant can use

| Feature | Tools |
| --- | --- |
| Organize folders | `create_folder`, `list_folders`, `search_folders` |
| Write, find, and revise notes | `create_note`, `grep_notes`, `read_note`, `edit_note` |
| Create and edit drawings | `create_drawing`, `read_drawing`, `edit_drawing`, `search_drawings` |
| Store and retrieve images | `upload_image_as_base64`, `upload_image_from_url`, `read_image` |
| Delegate work and follow up | `create_thread`, `list_threads`, `read_thread`, `send_to_thread` |

[Apache License 2.0](LICENSE) · [Changelog](CHANGELOG.md)
