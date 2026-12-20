# MimePad

[![CI on main](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/HashNuke/mimepad/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/HashNuke/mimepad)](https://github.com/HashNuke/mimepad/releases/latest)

**One notebook for you, your team, and your AI assistants.**

Sketch a system in the browser. Ask ChatGPT to turn the sketch into a plan. Open Codex in your terminal and pick up where you left off. With MimePad, everyone works from the same notes and drawings, even when the conversation changes.

MimePad is a self-hosted notebook with a built-in [Model Context Protocol (MCP)](https://modelcontextprotocol.io/) server. **One executable** serves the browser editor and MCP endpoint. Your notes, drawings, and images live in SQLite on your machine.

[Download MimePad](https://github.com/HashNuke/mimepad/releases/latest) · [Connect ChatGPT](docs/guide.md#connect-chatgpt) · [Read the guide](docs/guide.md)

## Take a project from sketch to handoff

Imagine your team is redesigning checkout. Draw the payment flow on an Excalidraw canvas, drag the design brief onto the board, and save both in your Engineering workspace. Then ask your assistant to fill in the gaps.

> Read the checkout diagram and the design brief. Add a section to the brief listing what happens when payment fails. Link me to the updated note.

Open the link, edit the Markdown, and add a screenshot. Tomorrow, start a fresh chat with another client that has access to the project.

> Find the checkout brief. Which failure cases still need a test?

## Give each client the right access

With MimePad 1.3.0, you choose what each client can see when you connect it. Give one assistant access to just the **Specs** folder in Design, another to every folder in Engineering, and keep your Personal notebook to yourself.

- **Selected workspaces** lets you pick individual folders in each workspace or include all its current and future folders.
- **All current and future workspaces** includes every folder in every workspace you can access, including those you join later.

Your workspace role still applies. A client you connect as a Viewer can read the brief but can’t edit it.

Open **Settings → MCP** to find setup instructions for Codex, Claude Code, OpenCode CLI, and other MCP clients. See connected clients, when they connected, and which workspaces and folders each can access. Revoke a connection without disconnecting the others.

## A notebook you can work in all day

- **Write in Markdown.** Edit tables and code blocks directly. Switch to source to see the exact Markdown, including code fences. Bundled fonts keep text and code consistent across devices.
- **Keep sketches close to the work.** Embed a drawing in a note, open it from the thumbnail, and edit the original canvas.
- **Find a decision fast.** Search note titles and text or look up a drawing by name. Browse 50 summaries at a time and load the full document when you open it.
- **Share a workspace.** Invite teammates by username or a one-time link. Assign Admin, Editor, or Viewer roles in each [workspace](docs/guide.md#workspaces-and-invitations). Recover individual documents from Trash, even after deleting a folder.
- **Make it yours.** In **Settings → General**, choose light or dark mode and search for your time zone by city or GMT offset. A local clock helps you check your choice.

## Get started

### Ask your assistant to install MimePad

```text
Download MimePad from https://github.com/HashNuke/mimepad/releases/latest,
verify the checksum, and run it as a background service on this machine.
Keep it local. Ask me before exposing it to the internet with Caddy.
```

### Manual setup

1. Download the **Linux x86-64** or **macOS Apple Silicon** archive from [GitHub Releases](https://github.com/HashNuke/mimepad/releases/latest). Verify its checksum, extract it, and put `mimepad` on your PATH. You can also [build from source](docs/guide.md#building-the-browser-notebook).
2. Run the setup wizard, set your owner password, and start the server.

   ```sh
   mimepad init
   mimepad password
   mimepad
   ```

3. Open [your notebook](http://127.0.0.1:8467/) and sign in as `owner`. Choose **New** to create a note or drawing. By default, MimePad stores your data in `~/.mimepad`.
4. Add `http://127.0.0.1:8467/mcp` to an OAuth-capable MCP client on the same machine. Sign in and approve access. For ChatGPT, follow the [HTTPS connection guide](docs/guide.md#connect-chatgpt).

**Upgrading?** [Back up your database and review the connection changes](docs/guide.md#accounts-and-upgrades) before starting the new binary.

[Apache License 2.0](LICENSE) · [Changelog](CHANGELOG.md)
