# Milestone: OpenCode threads and named projects

An MCP client with the `agents` grant can hand a task to OpenCode in a named checkout and follow up on it later. The same project selector works for Codex. The local OpenCode v2 service owns the sessions, their model settings, and execution. [OpenCode API](https://opencode.ai/docs/build/api)

## Tool contract

| Tool | OpenCode behavior |
| --- | --- |
| `create_thread` | Require `agent: "opencode"`, a project name, and a nonblank initial message. Resolve the project under the configured `projects_dir`, create a session at that absolute directory, and submit its first prompt. Return the session and accepted user-message IDs. |
| `list_threads` | List sessions known to the service, including existing sessions. Optionally pass `project` to filter by working directory. Repeat the filter with the returned cursor for the next page. |
| `read_thread` | Require `project` and check its resolved directory against the saved session before reading history. Return the session directory, model, status, outcome, and chronological message history grouped into turns. |
| `send_to_thread` | Address the existing session by ID. Submit a message in its saved workspace, optionally selecting a model or reasoning effort. Steer by default, or pass `queue: true` to wait for the current work to finish. |

The optional `model` is a string on creation and follow-up. A bare name selects the `opencode-go` provider. An explicit provider is preserved, including model IDs that themselves contain slashes. Omitting the entire argument leaves model selection to the session. [OpenCode Go](https://opencode.ai/docs/console/go/)

## Project selection

Set the top-level TOML key `projects_dir` to an absolute directory. Given `projects_dir = "/work/projects"` and `project: "website"`, both agents receive the resolved path to `/work/projects/website`. Reject missing projects, absolute names, traversal, and symlinks resolving outside the root before creating a thread. Both agents require an explicit project when creating a thread.

## Acceptance

- [x] Route all four MCP tools by agent and enforce the existing coding grant.
- [x] Pass the selected directory to Codex and OpenCode, and retain the saved directory on follow-ups.
- [x] Accept qualified and bare OpenCode model names, validate against the project’s enabled models, and apply an explicit change on a follow-up.
- [x] Exercise the tools through authenticated HTTP MCP with disposable project and service fixtures.
- [x] Verify a live handoff against OpenCode 2.4.1. A bare model name selected OpenCode Go, the created session appeared in the list with the expected working directory, and a follow-up using the qualified model recalled the first message.
