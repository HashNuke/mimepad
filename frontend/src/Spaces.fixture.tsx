import { useText } from "./i18n";
import {
  WorkspaceSettings,
  type PendingInvite,
  type Section,
} from "./WorkspaceSettings";
import { docs } from "./fixtures";
import { useEffect, useState } from "react";
import { Workspace, type Demo } from "./Workspace.fixture";
import {
  WorkspaceMenu,
  InvitationInbox,
  type Invitation,
  type Space,
  type Panel,
  type Failure,
  type Member,
  type Request,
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
const inbox: Invitation[] = [
  { id: "field", name: "Field notes", from: "nora", role: "editor" },
  { id: "archive", name: "Archive", from: "lucas", role: "viewer" },
];
export type Scenario = {
  secret?: Demo["secret"];
  release?: Demo["release"];
  start?: string;
  panel?: Panel | Section | "inbox" | "trash";
  failure?: Failure;
  loading?: boolean;
  slow?: boolean;
  initial?: SaveState;
  noInvites?: boolean;
  copyBlocked?: boolean;
  initialInviteMethod?: "username" | "link";
  theme?: Demo["theme"];
  pane?: Demo["pane"];
};
export function Spaces({
  secret,
  release = { current: "1.1.0" },
  start = "team",
  panel,
  failure,
  slow,
  loading,
  initial,
  noInvites,
  copyBlocked,
  initialInviteMethod,
  theme,
  pane = "nav",
}: Scenario) {
  const t = useText();
  const [inboxOpen, showInbox] = useState(panel === "inbox");
  const [section, navigate] = useState<Section | undefined>(
    panel === "settings" || panel === "leave" || panel === "members"
      ? panel
      : undefined,
  );
  const [creating, create] = useState(false);
  const [active, select] = useState(start);
  const [opened, markOpened] = useState(false);
  const [all, update] = useState(spaces);
  // Keep the address registry independent of the memberships visible in the switcher.
  const [claimed] = useState(
    () =>
      new Set([
        ...spaces.map((w) => w.slug),
        ...inbox.map((i) => i.name.toLowerCase().replace(" ", "-")),
      ]),
  );
  const current = all.find((w) => w.id === active)!;
  const [requests, respond] = useState(noInvites ? [] : inbox);
  const [groups, save] = useState<
    Record<string, { members: Member[]; pending: PendingInvite[] }>
  >({
    team: {
      members: initialMembers,
      pending: [{ id: "first", username: "jules", role: "editor" }],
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
          create(false);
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
          for (let n = 2; claimed.has(slug); n++)
            slug =
              base.slice(0, 62 - String(n).length).replace(/-$/, "") + "-" + n;
          claimed.add(slug);
          update([...all, { id, name: action.value, slug, role: "admin" }]);
          save({
            ...groups,
            [id]: { members: initialMembers.slice(0, 1), pending: [] },
          });
          markOpened(true);
          create(false);
          select(id);
          break;
        }
        case "general":
          if (current.slug !== action.slug && claimed.has(action.slug))
            return "taken";
          claimed.add(action.slug);
          amend({ slug: action.slug, name: action.name });
          break;
        case "link": {
          const link = {
            id: crypto.randomUUID(),
            role: action.role,
            createdAt: Date.now(),
          };
          members({ pending: [link, ...roster.pending] });
          action.onCreated(link.id);
          break;
        }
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
              {
                id: crypto.randomUUID(),
                username: action.value,
                role: action.role,
              },
            ],
          });
          break;
        case "revoke":
          members({
            pending: roster.pending.filter((m) => m.id !== action.value),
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
          navigate(undefined);
          markOpened(true);
          create(false);
          update(all.filter((w) => w !== current));
          select("me");
          break;
      }
    }
    const initialPanel =
      panel === "list" || panel === "create" ? panel : undefined;
    const control = (
      <WorkspaceMenu
        key={active + String(creating)}
        current={current}
        spaces={all}
        initialPanel={creating ? "create" : !opened ? initialPanel : undefined}
        loading={loading}
        onSettings={() => {
          markOpened(true);
          create(false);
          navigate("settings");
        }}
        onRequest={onRequest}
      />
    );
    const page = section ? (
      <WorkspaceSettings
        current={current}
        initialSection={section}
        initialInviteMethod={initialInviteMethod}
        onBack={() => navigate(undefined)}
        onCreate={() => {
          navigate(undefined);
          create(true);
        }}
        origin="https://notes.example.com"
        invitationURL={(invitation) => {
          const url = new URL(
            "./iframe.html?id=mimepad-workspaces-invitation--join&viewMode=story",
            location.href,
          );
          url.hash = new URLSearchParams({
            workspace: current.name,
            role: invitation.role,
            username: invitation.username ?? "",
            id: invitation.id,
          }).toString();
          return url.href;
        }}
        onCopy={(url) =>
          copyBlocked ? Promise.reject() : navigator.clipboard.writeText(url)
        }
        canLeave={!personal && !last}
        canEdit={current.role === "admin"}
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
    ) : null;
    const dialog = inboxOpen ? (
      <InvitationInbox
        invitations={requests}
        onRequest={onRequest}
        onClose={() => showInbox(false)}
      />
    ) : null;
    return {
      control,
      page,
      dialog,
      inbox: {
        label: t("space.inbox"),
        count: requests.length,
        open: () => showInbox(true),
      },
    };
  }
  return (
    <Workspace
      secret={
        current.personal && secret ? (opened ? "locked" : secret) : undefined
      }
      release={release}
      deleted={panel === "trash" && active === start ? "mixed" : undefined}
      initialTrash={panel === "trash" && !opened}
      key={active}
      theme={theme}
      memory={memory.get(active)}
      workspaceControl={menu}
      pane={pane}
      empty={!secret && !["team", "view", "studio"].includes(active)}
      initial={viewer ? "readonly" : !opened ? initial : "saved"}
      canPurge={current.role === "admin"}
    />
  );
}
