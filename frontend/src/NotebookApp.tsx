import type { HeldDrafts } from "./secretSession";
import { endpoint, type Link } from "./secretClient";
import { useEffect, useRef, useState, type ComponentProps } from "react";
import {
  notebook,
  request,
  RequestError,
  type User,
  type Snapshot,
  type DocumentRecord,
} from "./api";
import { Workspace } from "./Workspace";
import { Invitation, type InviteProps } from "./Invitation";
import { WorkspaceSettings, type Section } from "./WorkspaceSettings";
import {
  WorkspaceMenu,
  InvitationInbox,
  MissingPage,
  type MenuProps,
  type Space,
  type Invitation as Offer,
} from "./WorkspaceMenu";
import { Skeleton } from "./Controls";
import { useText } from "./i18n";
import type { Theme } from "./Settings";

type Index = { spaces: (Space & { last: boolean })[]; invitations: Offer[] };
type Roster = ComponentProps<typeof WorkspaceSettings>["roster"];
type Active = {
  index: Index;
  space: Space;
  initial: Snapshot;
  doc?: DocumentRecord;
  secret?: Link;
  roster?: Roster;
  section?: Section;
};
const list = () => request<Index>("/api/workspaces");
const send = (id: string, data: object, signal?: AbortSignal) =>
  request<{ id?: number; token?: string }>(
    "/api/workspaces/" + id,
    "POST",
    data,
    signal,
  );
const home = (space: Space) => "/w/" + space.slug;
const personal = (index: Index) => index.spaces.find((s) => s.personal)!;
const details = async (space: Space) =>
  space.role === "admin" && !space.personal
    ? await request<Roster>("/api/workspaces/" + space.id)
    : undefined;

export function Join({
  user,
  profile,
}: {
  user: User | null;
  profile: () => Promise<void>;
}) {
  const t = useText();
  const token = location.hash.slice(1);
  const [data, set] =
    useState<Pick<InviteProps, "name" | "role" | "from" | "username">>();
  const [invalid, deny] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState(false);
  const [outcome, done] = useState<"accept" | "decline">();
  useEffect(() => {
    void request<NonNullable<typeof data>>("/api/invitation", "POST", { token })
      .then(set)
      .catch(() => deny(true));
  }, [token]);
  async function act(work: () => Promise<void>) {
    if (busy) return;
    wait(true);
    fail(false);
    try {
      await work();
    } catch (e) {
      if (user && e instanceof RequestError && e.status === 404) deny(true);
      else fail(true);
    } finally {
      wait(false);
    }
  }
  if (!invalid && !data) return <Skeleton label={t("library.load")} />;
  return (
    <Invitation
      {...(data ?? { name: "", from: "", role: "viewer" })}
      signedIn={user?.username}
      invalid={invalid}
      busy={busy}
      error={error}
      outcome={outcome}
      onCredentials={(mode, username, password) =>
        void act(async () => {
          await request(
            mode === "login" ? "/api/session" : "/api/register",
            "POST",
            mode === "login"
              ? { username, password }
              : { username, password, token },
          );
          await profile();
        })
      }
      onRespond={(kind) =>
        void act(async () => {
          const result = await send("0", { kind, value: token });
          done(kind);
          const target =
            kind === "accept"
              ? (await list()).spaces.find((s) => s.id === String(result.id))
              : undefined;
          location.replace(target ? home(target) : "/");
        })
      }
    />
  );
}

export function NotebookApp(props: {
  user: User;
  expired: boolean;
  theme: Theme;
  onLogout: () => Promise<void>;
}) {
  const t = useText();
  const [held] = useState<HeldDrafts>(() => new Map());
  const [active, set] = useState<Active>();
  const [inbox, show] = useState(false),
    [creating, create] = useState(false),
    [error, fail] = useState<"missing" | "failed">();
  const flush = useRef<() => Promise<boolean>>(async () => true);
  const generation = useRef(0);
  const [verified, verify] = useState(props.user.session);
  const [offline, retry] = useState(false);
  const [attempt, again] = useState(0);
  const suspended = props.expired || verified !== props.user.session;
  const [settingsFailed, settingsError] = useState(false);
  const [switching, lock] = useState(false);
  const checkId = useRef(0);
  async function enter(
    index: Index,
    space: Space,
    path: string,
    signal?: AbortSignal,
    replace = false,
  ) {
    const ticket = ++generation.current;
    const api = notebook(space.id);
    const match = path.match(/\/(notes|drawings)\/(\d+)$/);
    const section = path.endsWith("/settings/members")
      ? "members"
      : path.endsWith("/settings")
        ? "settings"
        : undefined;
    let secret: Link | undefined;
    const [initial, doc, roster] = await Promise.all([
      api.load({}, signal),
      match
        ? api.read(match[1].slice(0, -1), Number(match[2])).catch(async (e) => {
            if (
              !space.personal ||
              !(e instanceof RequestError) ||
              e.status !== 404
            )
              throw e;
            secret = await endpoint(space.id)<Link>(
              {
                op: "locate",
                kind: match[1].slice(0, -1),
                id: Number(match[2]),
              },
              signal,
            );
            return undefined;
          })
        : undefined,
      section ? details(space) : undefined,
    ]);
    if (signal?.aborted || ticket !== generation.current) return;
    if (active && !active.section && !(await flush.current()))
      throw new Error("Unsaved draft");
    if (signal?.aborted || ticket !== generation.current) return;
    lock(true);
    try {
      await send(space.id, { kind: "switch" }, signal);
    } finally {
      lock(false);
    }
    if (signal?.aborted || ticket !== generation.current) return;
    const url = doc
      ? doc.url + (replace ? location.search + location.hash : "")
      : path;
    if (replace) history.replaceState(null, "", url);
    else history.pushState(null, "", url);
    verify(props.user.session);
    set({
      index,
      space: { ...space, role: initial.role },
      initial,
      secret,
      doc,
      roster,
      section,
    });
    fail(undefined);
    show(false);
    create(false);
  }
  async function start() {
    fail(undefined);
    try {
      const index = await list();
      const path = location.pathname;
      const space =
        path === "/"
          ? (index.spaces.find((s) => s.last) ?? personal(index))
          : index.spaces.find((s) => s.slug === path.split("/")[2]);
      if (!space) {
        fail("missing");
        return;
      }
      await enter(
        index,
        space,
        path === "/" ? home(space) : path,
        undefined,
        true,
      );
    } catch (e) {
      fail(
        e instanceof RequestError && e.status === 404 ? "missing" : "failed",
      );
    }
  }
  useEffect(() => {
    void start();
    return () => {
      generation.current++;
    };
  }, []);
  useEffect(() => {
    if (props.expired) {
      generation.current++;
      return;
    }
    if (!active) return;
    let live = true;
    const check = async () => {
      const id = ++checkId.current;
      const ticket = generation.current;
      try {
        const index = await list();
        if (!live || id !== checkId.current || ticket !== generation.current)
          return;
        const space = index.spaces.find((s) => s.id === active.space.id);
        if (!space) {
          flush.current = async () => true;
          set(undefined);
          history.replaceState(null, "", "/");
          const target = personal(index);
          await enter(index, target, home(target), undefined, true).catch(() =>
            fail("failed"),
          );
        } else {
          if (
            space.role !== active.space.role ||
            space.slug !== active.space.slug
          ) {
            ++generation.current;
            if (active.section && space.slug !== active.space.slug)
              history.replaceState(null, "", home(space) + "/settings");
          }
          verify(props.user.session);
          retry(false);
          set((old) =>
            old && old.space.id === space.id
              ? {
                  ...old,
                  index,
                  space,
                  roster: space.role === "admin" ? old.roster : undefined,
                }
              : old,
          );
        }
      } catch {
        if (live && suspended) retry(true);
      }
    };
    const focus = () => void check();
    if (suspended) focus();
    const timer = setInterval(focus, 30000);
    const pop = () => {
      if (
        location.pathname.split("/")[2] !== active.space.slug ||
        active.section ||
        location.pathname.includes("/settings")
      )
        location.reload();
    };
    window.addEventListener("popstate", pop);
    window.addEventListener("focus", focus);
    window.addEventListener("mimepad-check", focus);
    return () => {
      clearInterval(timer);
      live = false;
      window.removeEventListener("popstate", pop);
      window.removeEventListener("focus", focus);
      window.removeEventListener("mimepad-check", focus);
    };
  }, [
    active?.space.id,
    active?.section,
    active?.space.role,
    active?.space.slug,
    props.expired,
    props.user.session,
    suspended,
    attempt,
  ]);
  if (error === "missing")
    return <MissingPage onHome={() => location.assign("/")} />;
  if (error)
    return <button onClick={() => void start()}>{t("shared.retry")}</button>;
  if (!active) return <Skeleton label={t("library.load")} />;
  const { space, index, roster, section } = active;
  const onRequest: MenuProps["onRequest"] = async (action, signal) => {
    const ticket = ++generation.current;
    let removed = false;
    const stale = () =>
      ticket !== generation.current || (!removed && signal.aborted);
    try {
      const switching = ["switch", "create", "accept", "leave"].includes(
        action.kind,
      );
      if (switching && !section && !(await flush.current())) return "saveFirst";
      if (stale()) return;
      const result =
        action.kind === "switch"
          ? { id: Number(action.value) }
          : await send(
              space.id,
              action.kind === "general" && space.personal
                ? { ...action, name: "Personal" }
                : action,
              signal,
            );
      if (stale()) return;
      function clearAccess() {
        removed = true;
        set(undefined);
        flush.current = async () => true;
        history.replaceState(null, "", "/");
      }
      if (action.kind === "leave") clearAccess();
      const next = await list();
      if (stale()) return;
      const here = next.spaces.find((s) => s.id === space.id);
      if (!here && !removed) clearAccess();
      if (switching || !here) {
        const target =
          action.kind === "leave" || !here
            ? personal(next)
            : next.spaces.find((s) => s.id === String(result.id));
        if (!target) return "failSwitch";
        await enter(
          next,
          target,
          home(target),
          removed ? undefined : signal,
          removed,
        );
      } else {
        const updated = section ? await details(here) : undefined;
        const initial = section
          ? await notebook(here.id).load()
          : active.initial;
        if (stale()) return;
        if (here.slug !== space.slug)
          history.replaceState(null, "", home(here) + "/settings");
        set({ ...active, initial, space: here, index: next, roster: updated });
        if (action.kind === "link" && result.token)
          action.onCreated(result.token);
      }
    } catch (e) {
      if (removed) {
        fail("failed");
        return;
      }
      if (
        action.kind === "general" &&
        e instanceof RequestError &&
        e.status === 409
      )
        return "taken";
      if (action.kind === "invite") return "failInvite";
      return action.kind === "switch" ? "failSwitch" : "failed";
    }
  };
  function back(open = false) {
    ++generation.current;
    history.pushState(null, "", home(space));
    create(open);
    set((old) => old && { ...old, section: undefined, doc: undefined });
  }
  if (section && suspended)
    return offline && !props.expired ? (
      <button onClick={() => again(attempt + 1)}>{t("shared.retry")}</button>
    ) : null;
  if (section)
    return (
      <WorkspaceSettings
        current={space}
        initialSection={section}
        roster={roster}
        canEdit={space.role === "admin"}
        canLeave={
          !space.personal && !roster?.members.some((m) => m.self && m.protected)
        }
        origin={location.origin}
        invitationURL={(invite) => location.origin + "/invite#" + invite.id}
        onCopy={(url) => navigator.clipboard.writeText(url)}
        onRequest={onRequest}
        onBack={() => back()}
        onCreate={() => back(true)}
        onSection={(value) =>
          history.pushState(
            null,
            "",
            home(space) + "/settings" + (value === "members" ? "/members" : ""),
          )
        }
      />
    );
  return (
    <>
      {suspended &&
        !props.expired &&
        (offline ? (
          <button onClick={() => again(attempt + 1)}>
            {t("shared.retry")}
          </button>
        ) : (
          <Skeleton label={t("library.load")} />
        ))}
      <div style={{ display: "contents" }} inert={switching}>
        <Workspace
          onRole={(role) => {
            ++generation.current;
            set((prev) =>
              prev && prev.space.id === space.id
                ? { ...prev, space: { ...prev.space, role }, roster: undefined }
                : prev,
            );
          }}
          settingsFailed={settingsFailed}
          dismissError={() => settingsError(false)}
          key={space.id}
          {...props}
          expired={suspended}
          space={space}
          initial={active.initial}
          initialDocument={active.doc}
          initialSecret={active.secret}
          held={held}
          beforeLeave={flush}
          inbox={{
            label: t("space.inbox"),
            count: index.invitations.length,
            open: () => show(true),
          }}
          workspaceControl={
            <WorkspaceMenu
              current={space}
              spaces={index.spaces}
              initialPanel={creating ? "create" : undefined}
              onRequest={onRequest}
              onSettings={() =>
                void (async () => {
                  settingsError(false);
                  const ticket = ++generation.current;
                  if (!(await flush.current()) || ticket !== generation.current)
                    return;
                  try {
                    const roster = await details(space);
                    if (
                      ticket !== generation.current ||
                      !(await flush.current()) ||
                      ticket !== generation.current
                    )
                      return;
                    history.pushState(null, "", home(space) + "/settings");
                    set({ ...active, section: "settings", roster });
                    create(false);
                  } catch {
                    if (ticket === generation.current) settingsError(true);
                  }
                })()
              }
            />
          }
        />
      </div>
      {inbox && !suspended && (
        <InvitationInbox
          invitations={index.invitations}
          onClose={() => show(false)}
          onRequest={onRequest}
        />
      )}
    </>
  );
}
