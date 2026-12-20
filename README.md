# MimePad

[![CI on main](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/HashNuke/mimepad)](https://github.com/HashNuke/mimepad/releases/latest)
[![Changelog](https://img.shields.io/badge/Changelog-6543da)](CHANGELOG.md)

**One notebook for you, your team, and your AI assistants**

- 📝 Markdown notes and editable Excalidraw diagrams
- 💬 Shared context across chats and MCP clients
- 🔐 Per-client access to workspaces and folders
- 🏠 Self-hosted · One binary · Local SQLite storage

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

[1.2.0 setup instructions](https://github.com/HashNuke/mimepad/blob/v1.2.0/docs/guide.md#accounts-and-upgrades)

[Install the release](docs/guide.md#install-a-release), then run these commands with your preferred username in place of `alex`.

```sh
mimepad init
mimepad adduser alex
mimepad
```

[Open MimePad in your browser](http://127.0.0.1:8467/) and sign in with your username and password.

[Scripted setup](docs/guide.md#scripted-setup)

**Optional** — To connect a local AI assistant that supports [MimePad’s OAuth requirements](docs/guide.md#connect-chatgpt), add `http://127.0.0.1:8467/mcp` as an MCP server in its settings.

## License

Copyright 2026 Akash Manohar John

[Apache License 2.0](LICENSE)
