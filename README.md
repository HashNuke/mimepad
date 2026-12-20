# ![MimePad](src/branding/mimepad.svg)

[![CI on main](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/HashNuke/mimepad)](https://github.com/HashNuke/mimepad/releases/latest)
[![Changelog](https://img.shields.io/badge/Changelog-6543da)](CHANGELOG.md)

**MimePad is a self-hosted, collaborative notebook for humans and AI assistants.**

A shared knowledge base where you write, draw, collaborate, and give AI assistants access to exactly what they need.

- 📝 Rich Markdown editing with live formatting
- 🎨 Editable diagrams and whiteboards with Excalidraw
- 👥 Private and shared workspaces with role-based permissions
- 🔍 Full-text search across your notes
- 🤖 Native MCP integration for AI assistants
- 🔐 Per-client workspace and folder permissions
- ♻️ Recoverable documents and folders
- 🏠 Self-hosted, single binary, SQLite storage

**Your notes. Your infrastructure. Shared context across every AI assistant.**

**[Download MimePad](https://github.com/HashNuke/mimepad/releases/latest)** · [Connect ChatGPT](docs/guide.md#connect-chatgpt) · [User guide](docs/guide.md)

## Ask your assistant to install MimePad

```text
Download MimePad from https://github.com/HashNuke/mimepad/releases/latest,
verify the checksum, and install it on this machine. Run mimepad init.
Ask me for a username. Show me the mimepad adduser command to run
in my terminal so I can enter my password privately. Follow the installed
version’s instructions if they differ. Then start MimePad as a background service.
Keep it local. Ask me before exposing it to the internet with Caddy.
```

## Manual setup

[Legacy setup instructions for 1.2.0](https://github.com/HashNuke/mimepad/blob/v1.2.0/docs/guide.md#accounts-and-upgrades)

[Install the release](docs/guide.md#install-a-release), then run these commands with your preferred username in place of `alex`.

```sh
mimepad init
mimepad adduser alex
mimepad
```

[Open MimePad in your browser](http://127.0.0.1:8467/) and sign in with your username and password.

[Scripted setup](docs/guide.md#scripted-setup)

If you use a local AI assistant that supports [MimePad’s OAuth requirements](docs/guide.md#connect-chatgpt), add `http://127.0.0.1:8467/mcp` as an MCP server in its settings.

## License

Copyright 2026 Akash Manohar John

[Apache License 2.0](LICENSE)
