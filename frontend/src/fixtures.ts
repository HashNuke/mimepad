import type { DocumentItem } from "./types";
export const folders = [
  "Engineering",
  "Design",
  "Research",
  "Personal",
  "Reading list",
];
export const docs: DocumentItem[] = [
  {
    id: 7,
    kind: "note",
    title: "Offline sync strategy",
    snippet:
      "Changes should feel instant, even on a slow or unreliable connection.",
    folder: "Engineering",
    date: "2026-12-19T10:42:00Z",
    group: "Today",
    starred: true,
  },
  {
    id: 7,
    kind: "drawing",
    title: "Sync architecture",
    snippet: "Local store, pending writes and the remote API.",
    folder: "Engineering",
    date: "2026-12-19T09:18:00Z",
    group: "Today",
  },
  {
    id: 8,
    kind: "note",
    title: "Interview notes",
    snippet: "Three patterns came up in the first round of usability sessions.",
    folder: "Research",
    date: "2026-12-18T16:20:00Z",
    group: "Yesterday",
  },
  {
    id: 9,
    kind: "note",
    title: "Typography guidelines",
    snippet:
      "Use a short measure for long passages and leave space around figures.",
    folder: "Design",
    date: "2026-12-18T14:10:00Z",
    group: "Yesterday",
    starred: true,
  },
  {
    id: 10,
    kind: "drawing",
    title: "Onboarding flow",
    snippet: "First run and account setup.",
    folder: "Design",
    date: "2026-12-15T10:00:00Z",
    group: "Past 7 days",
  },
  {
    id: 11,
    kind: "note",
    title: "Books for the winter",
    snippet: "The Dispossessed, A Pattern Language and The City & the City.",
    folder: "Reading list",
    date: "2026-12-14T12:00:00Z",
    group: "Past 7 days",
  },
  {
    id: 12,
    kind: "note",
    title: "Weekend in Kyoto",
    snippet: "Start at the river and take the train up to Kurama.",
    folder: "Personal",
    date: "2026-12-13T11:00:00Z",
    group: "Past 7 days",
  },
];
export const markdown = `# Designing for offline use

Changes should feel instant, even on a slow or unreliable connection. Write to the local store first and sync in the background when the network returns.

## How it works

![Offline synchronization](/drawings/7)

Each edit gets a unique \`operation_id\` before it enters the queue. The server uses this ID to ignore duplicates when a request is retried.

## Handling conflicts

- [x] Keep a local copy of every pending change.
- [x] Retry failed writes with exponential backoff.
- [ ] Show both versions when the same field changes twice.`;
export const csv = `Operation,Pending,Retried
Create,12,0
Update,8,2
Delete,3,1`;
