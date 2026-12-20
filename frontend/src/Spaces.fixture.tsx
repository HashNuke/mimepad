import { docs } from "./fixtures";
import { useEffect, useState } from "react";
import { Workspace, type Demo } from "./Workspace.fixture";
import {
  WorkspaceMenu,
  type Space,
  type Panel,
  type Failure,
  type Member,
  type Request,
  type MenuProps,
} from "./WorkspaceMenu";
import type { SaveState } from "./types";

const spaces: Space[] = [
  {
    id: "me",
    name: "Personal",
    slug: "personal-2",
    role: "admin",
    personal: true,
  },
  { id: "team", name: "Northstar", slug: "northstar", role: "admin" },
  { id: "studio", name: "Studio", slug: "studio", role: "editor" },
  {
    id: "view",
    name: "Field research",
    slug: "field-research",
    role: "viewer",
  },
  {
    id: "long",
    name: "Northstar research and product development",
    slug: "northstar-research",
    role: "viewer",
  },
  { id: "other", name: "Studio", slug: "studio-london", role: "viewer" },
];
const initialMembers: Member[] = [
  { username: "mira", self: true, role: "admin" },
  { username: "sam", role: "editor" },
  { username: "lin", role: "viewer" },
];
const inbox: MenuProps["invitations"] = [
  { id: "field", name: "Field notes", from: "nora", role: "editor" },
  { id: "archive", name: "Archive", from: "lucas", role: "viewer" },
];
export type Scenario = {
  start?: string;
  panel?: Panel;
  failure?: Failure;
  loading?: boolean;
  slow?: boolean;
  initial?: SaveState;
  noInvites?: boolean;
  onlyMenu?: boolean;
  theme?: Demo["theme"];
  pane?: Demo["pane"];
};
export function Spaces({
  start = "team",
  panel,
  failure,
  slow,
  loading,
  initial,
  noInvites,
  onlyMenu,
  theme,
  pane = "nav",
}: Scenario) {
  const [active, select] = useState(start);
  const [opened, markOpened] = useState(false);
  const [all, update] = useState(spaces);
  const current = all.find((w) => w.id === active)!;
  const [requests, respond] = useState(noInvites ? [] : inbox);
  const [groups, save] = useState<
    Record<string, { members: Member[]; pending: Member[] }>
  >({
    team: {
      members: initialMembers,
      pending: [{ username: "jules", role: "editor" }],
    },
  });
  const [memory] = useState(
    () => new Map<string, NonNullable<Demo["memory"]>>(),
  );
  useEffect(
    () => () =>
      memory.forEach((m) =>
        m.uploads?.forEach((url) => URL.revokeObjectURL(url)),
      ),
    [memory],
  );
  if (!memory.has(active)) {
    const items =
      active === "studio"
        ? docs.filter((d) => d.folder === "Design")
        : active === "view"
          ? docs.filter((d) => d.folder === "Research")
          : active === "me"
            ? docs.filter(
                (d) => d.folder === "Reading list" || d.folder === "Personal",
              )
            : [];
    const groups = [...new Set(items.map((d) => d.folder))];
    memory.set(
      active,
      items.length
        ? {
            snapshot: {
              items,
              groups,
              drafts: {},
              trash: [],
              colors: new Map(),
            },
          }
        : {},
    );
  }
  const [once, reset] = useState(failure);
  const roster = groups[active];
  const last =
    !!roster && !roster.members.some((m) => !m.self && m.role === "admin");
  const viewer = current.role === "viewer";
  const personal = !!current.personal;
  function menu(state: SaveState) {
    async function onRequest(
      action: Request,
      signal: AbortSignal,
    ): Promise<Failure | void> {
      if (
        ["switch", "create", "leave"].includes(action.kind) &&
        ["failed", "conflict", "editing", "saving"].includes(state)
      )
        return "saveFirst";
      await new Promise((resolve) => setTimeout(resolve, slow ? 3500 : 130));
      if (signal.aborted) return;
      if (once) {
        reset(undefined);
        return once;
      }
      const amend = (patch: Partial<Space>) =>
        update(all.map((w) => (w === current ? { ...w, ...patch } : w)));
      const members = (patch: Partial<typeof roster>) =>
        save({ ...groups, [active]: { ...roster, ...patch } });
      switch (action.kind) {
        case "switch":
          markOpened(true);
          select(action.value);
          break;
        case "create": {
          const id = crypto.randomUUID();
          const base =
            action.value
              .toLowerCase()
              .replace(/[^a-z0-9]+/g, "-")
              .slice(0, 63)
              .replace(/^-|-$/g, "") || "workspace";
          let slug = base;
          for (let n = 2; all.some((w) => w.slug === slug); n++)
            slug = base.slice(0, 62 - String(n).length) + "-" + n;
          update([...all, { id, name: action.value, slug, role: "admin" }]);
          save({
            ...groups,
            [id]: { members: initialMembers.slice(0, 1), pending: [] },
          });
          markOpened(true);
          select(id);
          break;
        }
        case "slug":
          if (all.some((w) => w.slug === action.value)) return "taken";
          amend({ slug: action.value });
          break;
        case "invite":
          if (
            [...roster.members, ...roster.pending].some(
              (m) => m.username === action.value,
            )
          )
            return "failInvite";
          members({
            pending: [
              ...roster.pending,
              { username: action.value, role: action.role },
            ],
          });
          break;
        case "revoke":
          members({
            pending: roster.pending.filter((m) => m.username !== action.value),
          });
          break;
        case "remove":
          members({
            members: roster.members.filter((m) => m.username !== action.value),
          });
          break;
        case "role":
          members({
            members: roster.members.map((m) =>
              m.username === action.value ? { ...m, role: action.role } : m,
            ),
          });
          if (roster.members.some((m) => m.username === action.value && m.self))
            amend({ role: action.role });
          break;
        case "accept":
        case "decline": {
          const i = requests.find((i) => i.id === action.value)!;
          respond(requests.filter((x) => x !== i));
          if (action.kind === "accept")
            update([
              ...all,
              { ...i, slug: i.name.toLowerCase().replace(" ", "-") },
            ]);
          break;
        }
        case "leave":
          markOpened(true);
          update(all.filter((w) => w !== current));
          select("me");
          break;
      }
    }
    return (
      <WorkspaceMenu
        key={active}
        current={current}
        spaces={all}
        invitations={requests}
        origin="https://notes.example.com"
        initialPanel={!opened ? panel : undefined}
        loading={loading}
        canLeave={!personal && !last}
        canEditAddress={current.role === "admin"}
        roster={
          roster && current.role === "admin"
            ? {
                ...roster,
                members: roster.members.map((m) => ({
                  ...m,
                  protected: m.self && last,
                })),
              }
            : undefined
        }
        onRequest={onRequest}
      />
    );
  }
  if (onlyMenu) return menu("saved");
  return (
    <Workspace
      key={active}
      theme={theme}
      memory={memory.get(active)}
      workspaceControl={menu}
      pane={pane}
      empty={!["team", "view", "studio"].includes(active)}
      initial={viewer ? "readonly" : !opened ? initial : "saved"}
      canPurge={current.role === "admin"}
    />
  );
}
