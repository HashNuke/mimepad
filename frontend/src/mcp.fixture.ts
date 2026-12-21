// From logo_uri in https://chatgpt.com/oauth/client.json. Storybook only.
import logo from "./chatgpt.fixture.png";
export const client = {
  clientId: "https://chatgpt.com/oauth/client.json",
  logo,
  endpoint: "https://notes.example.com/mcp",
};
export const access = ["Personal", "Design", "Engineering"].map((name, i) => ({
  name,
  id: i + 1,
  folders: [
    ["Work", "Journal"],
    ["Specs", "Brand", "Archive"],
    ["Roadmap", "Architecture", "Releases"],
  ][i].map((name, j) => ({ name, id: i + "-" + j })),
}));
import type { Account } from "./Connections";
export const account: Account = {
  username: "Mira Patel",
  endpoint: client.endpoint,
  now: Date.UTC(2026, 11, 20, 13),
  onRetry: () => {},
  onRevoke: async () => true,
  grants: [
    {
      id: "a",
      name: "ChatGPT",
      clientId: client.clientId,
      logo,
      connected: Date.UTC(2026, 11, 20, 10),
      future: false,
      spaces: [
        { name: "Design", folders: ["Specs", "Brand"] },
        {
          name: "Engineering",
          folders: ["Roadmap", "Architecture", "Releases"],
        },
      ],
    },
    {
      id: "b",
      name: "Codex",
      clientId: "https://codex.example.com/client.json",
      connected: Date.UTC(2026, 11, 16, 10),
      future: true,
      spaces: access.map((w) => ({
        name: w.name,
        personal: w.id === 1,
        folders: "all",
      })),
    },
  ],
};

export const nestedAccess = {
  ...access[1],
  folders: ["Mobile", "Mobile › Sync", "Web › Sync"].map((name, i) => ({
    name,
    id: "folder-" + i,
  })),
};
