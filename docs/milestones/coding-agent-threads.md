# Milestone: Manage coding-agent threads through Mimepad

An authorized MCP client can find an existing coding conversation on this machine, read its history, and send a follow-up. It can also start a task in a new thread with an initial message and an optional model. Deliver and verify the four tools against the running local Codex daemon first. Keep the tool contracts usable with ACP sessions so Claude Code and OpenCode can use the same interface.

## MCP tools

| Tool | Arguments | Expected behavior |
| --- | --- | --- |
| `list_threads` | `agent`, optional `project` and `cursor` | Return a page of thread IDs and available summary metadata, plus the next cursor. Include threads created outside Mimepad that the backend makes available. |
| `read_thread` | `agent`, `thread_id`, `project` | Verify the working directory and return the conversation in chronological order, preserving message roles and turn boundaries. Reading must not start a model turn. |
| `create_thread` | `agent`, `project`, `message`, optional `model` and `reasoning_effort` | Require a nonblank initial message before creating the thread. Send it as the first prompt and return the thread ID once the backend accepts the turn. Accept a backend model ID, apply it before the first prompt, and report the effective model when the backend exposes it. Omission selects the backend default. Return a clear error if the requested model cannot be used. |
| `send_to_thread` | `agent`, `thread_id`, `message`, optional `model` and `reasoning_effort` | Start a turn in that thread with its existing context. Return the thread ID and acknowledge acceptance so the caller can read the reply later. Steer an active turn by default. Pass `queue: true` to enqueue the message. |

Use the `agent` and opaque `thread_id` together for every lookup. For example, call `create_thread` with `{"agent":"codex","project":"my-app","message":"Summarize the test failures.","model":"<supported-model-id>"}`, then pass the returned ID to `send_to_thread` with a follow-up.

## Implementation tasks

- [x] Verify which ACP adapter can list and reopen a known thread from the running local Codex daemon. Check capabilities during initialization. For creation, call `session/new`, apply the selected model, then send the initial message with `session/prompt`. Use `session/prompt` for subsequent messages. Map listing to `session/list`, and reading to history replay from `session/load`. If the adapter cannot address the existing daemon, use its native App Server connection for Codex. [ACP session setup](https://agentclientprotocol.com/protocol/v1/session-setup) · [ACP session listing](https://agentclientprotocol.com/protocol/v1/session-list) · [Codex App Server](https://developers.openai.com/codex/app-server/)
- [x] Register the four tools on the authenticated MCP endpoint. Update OAuth scope handling and owner-facing consent so clients with an existing notes-only grant need fresh authorization to delegate coding work.
- [x] Implement creation-time model selection. Exercise a supported model, an omitted model, and an unavailable model. Verify the model actually used on the first turn and ensure an explicit request cannot silently fall back.
- [x] **Investigate model changes on follow-up messages.** Create a thread with model A and an initial message, then try sending a follow-up with model B in the same thread. Check the effective model, verify prior context is available, and send a third message with the model omitted to determine whether the override persists. Repeat after reconnecting and record the backend and adapter versions. If supported, specify the semantics of an optional `model` on `send_to_thread`, including how concurrent posts are handled if model selection is a separate session operation. The deliverable for this task is a finding and an API decision.
- [x] Document supported operations per backend, including errors for unavailable capabilities, unknown IDs, rejected models, and connection failures.

## Acceptance

- [x] Through MCP, list and read a pre-existing Codex thread. Reconnect and use the same ID to retrieve its history.
- [x] Verify a missing or blank message is rejected before thread creation. Create a disposable thread with an explicit model and an initial message, send one follow-up, and read back both exchanges in order. Verify the follow-up used the first exchange as context.
- [x] Exercise the public tools through the HTTP MCP endpoint using disposable fixtures under the project's gitignored `tmp/`. Cover default and rejected models, unsupported capabilities, and authorization with a notes-only grant.
- [x] Record the follow-up model experiment and its outcome in this document, including the behavior callers should expect when the model argument is omitted.

## Implementation and verification

The Codex ACP adapter 2.13.0 advertised listing and history replay during initialization. In a local probe it listed and loaded a saved thread created by the daemon and replayed eight updates. Its transport launches a separate Codex App Server process. Mimepad therefore connects directly to the existing daemon over its Unix WebSocket so it can observe live thread state and submit turns to the same server. [Codex ACP adapter](https://github.com/agentclientprotocol/codex-acp) · [Codex App Server](https://developers.openai.com/codex/app-server/)

With Codex 0.174.0, a disposable thread received three instructions across fresh connections. The first turn used `gpt-6.2-sol` and supplied a token to remember. The second specified `gpt-6.1-sol` and recalled the token. The third omitted the model and recalled the same token again. The saved turn contexts recorded the models as `gpt-6.2-sol`, `gpt-6.1-sol`, and `gpt-6.1-sol`. The MCP API therefore accepts an optional `model` on follow-ups. Selection travels with the message in the same `turn/start` request. Mimepad serializes its busy check and submission across clients.

The HTTP MCP acceptance run listed a thread created directly through the daemon, read it, restarted Mimepad, and read the same turns again. It created threads with both an explicit model and the daemon default, read the first exchange and subsequent follow-ups, and rejected invalid creation arguments. Automated HTTP tests exercise the daemon protocol with a disposable Unix socket and both OAuth scope levels. The owner OAuth test reopens a version 5 database with an active grant and verifies that refresh preserves its notes-only permissions.
