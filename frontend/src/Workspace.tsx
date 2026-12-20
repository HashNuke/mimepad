import { useEffect, useReducer, useState, useRef } from "react";
import { useIntl } from "react-intl";
import { Library } from "./Library";
import { Note, CompareVersions } from "./Note";
import { Settings, type Theme } from "./Settings";
import { SaveStatus } from "./Controls";
import { DrawingTools } from "./drawings";
import { Board, BoardFiles, useThumbnails } from "./Board";
import { useText } from "./i18n";
import { keyOf, type DocumentItem, type Scope, type TrashEntry } from "./types";
import {
  captureSession,
  request,
  menuRelease,
  execute,
  load,
  upload,
  type User,
  type Snapshot,
  type DocumentRecord,
} from "./api";
import { Draft } from "./draft";
import { firstLineTitle } from "./noteTitle";

const all: Scope = { collection: "All documents" };
const route = () =>
  location.pathname.replace(
    /^\/(notes|drawings)\/(\d+)$/,
    (_, plural, id) => plural.slice(0, -1) + "-" + id,
  );
type Identity = Pick<DocumentItem, "kind" | "id">;
const identity = ({ kind, id }: Identity) => ({ kind, id });

export function Workspace({
  user,
  expired,
  onLogout,
  theme,
  onThemeChange,
}: {
  user: User;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
  expired: boolean;
  onLogout: () => Promise<void>;
}) {
  const t = useText(),
    intl = useIntl();
  const [data, setData] = useState<Snapshot>();
  const [cached, setCached] = useState<User>();
  const menuRequest = useRef(0);
  async function refreshRelease() {
    const id = ++menuRequest.current;
    try {
      const profile = await request<User>("/api/session");
      if (id === menuRequest.current && profile.session === user.session)
        setCached(profile);
    } catch {
      // Keep the last known version when the server is unreachable.
    }
  }
  const [failed, fail] = useState(false);
  const [pending, setPending] = useState(false);
  const [query, search] = useState("");
  const [scope, setScope] = useState<Scope>(all);
  const [selected, select] = useState(route);
  const active = useRef(selected);
  active.current = selected;
  const [boardVersion, resetBoard] = useReducer((v) => v + 1, 0);
  const suspended = useRef(expired);
  suspended.current = expired;
  const [settings, showSettings] = useState(false);
  const [zone, setZone] = useState(
    user.timeZone ??
      Intl.DateTimeFormat()
        .resolvedOptions()
        .timeZone.replace(/^UTC$/, "Etc/UTC"),
  );
  const [savingZone, saveZone] = useState(false);
  const [zoneError, setZoneError] = useState(false);
  const [latest, compare] = useState<DocumentRecord>();
  const [insert, showInsert] = useState(false);
  const drafts = useRef(new Map<string, Draft>()).current;
  const boards = useRef(new Map<string, BoardFiles>()).current;
  const [, redraw] = useReducer((x) => x + 1, 0);
  const serial = useRef(0);
  const changing = useRef(false);
  function board(key: string) {
    let files = boards.get(key);
    if (!files) {
      files = new BoardFiles();
      boards.set(key, files);
    }
    return files;
  }
  function draftFor(doc: DocumentRecord) {
    const key = keyOf(doc);
    let draft = drafts.get(key);
    if (!draft) {
      draft = new Draft(
        doc.content,
        doc.revision,
        async (content, revision) => {
          if (suspended.current) throw new Error("Session expired");
          const check = captureSession();
          const body =
            doc.kind === "drawing" ? await board(key).pack(content) : content;
          if (suspended.current || drafts.get(key) !== draft)
            throw new Error("Inactive draft");
          check();
          const saved = await execute("save", {
            ...identity(doc),
            content: body,
            revision,
          });
          setData(
            (current) =>
              current && {
                ...current,
                documents: current.documents
                  .map((d) =>
                    keyOf(d) !== key
                      ? d
                      : {
                          ...d,
                          revision: saved.revision,
                          content: body,
                          updated: Date.now(),
                        },
                  )
                  .sort((a, b) => b.updated - a.updated),
              },
          );
          return saved.revision;
        },
        redraw,
      );
      drafts.set(key, draft);
    }
    return draft;
  }
  async function refresh() {
    const ticket = ++serial.current;
    const next = await load();
    if (ticket !== serial.current) return;
    for (const [key, draft] of drafts) {
      const doc = next.documents.find((d) => keyOf(d) === key);
      if (draft.state !== "saved") continue;
      if (!doc || doc.revision > draft.revision) {
        draft.dispose();
        drafts.delete(key);
        boards.delete(key);
        if (active.current === key) resetBoard();
      } else if (doc.revision < draft.revision) {
        return refresh();
      }
    }
    setData(next);
    fail(false);
  }
  useEffect(() => {
    void refresh().catch(() => fail(true));
    const pop = () => select(route());
    const protect = (e: BeforeUnloadEvent) => {
      if ([...drafts.values()].some((d) => d.state !== "saved"))
        e.preventDefault();
    };
    window.addEventListener("popstate", pop);
    window.addEventListener("beforeunload", protect);
    return () => {
      suspended.current = true;
      serial.current++;
      window.removeEventListener("popstate", pop);
      window.removeEventListener("beforeunload", protect);
      for (const draft of drafts.values()) draft.dispose();
    };
  }, []);
  function open(doc?: Identity) {
    compare(undefined);
    showInsert(false);
    const path = doc ? "/" + doc.kind + "s/" + doc.id : "/";
    if (path !== location.pathname) history.pushState(null, "", path);
    select(doc ? keyOf(doc) : "");
    search("");
  }
  async function flush() {
    for (const draft of drafts.values())
      if (draft.state !== "saved" && !(await draft.flush())) return false;
    return true;
  }
  async function mutate(
    op: string,
    body: object,
    after?: (id: number) => void,
  ) {
    if (changing.current || suspended.current) return;
    changing.current = true;
    setPending(true);
    try {
      if (!(await flush()) || suspended.current) return;
      const result = await execute(op, body);
      await refresh();
      after?.(result.id);
    } catch {
      fail(true);
    } finally {
      changing.current = false;
      setPending(false);
    }
  }

  const format = (time: number) =>
    intl.formatDate(time, { timeZone: zone, dateStyle: "medium" });
  const today = format(Date.now());
  const yesterday = format(Date.now() - 86400000);
  const documents: DocumentItem[] = (data?.documents ?? []).map((d) => {
    const draft = drafts.get(keyOf(d));
    const text = d.kind === "note" ? (draft?.content ?? d.content) : "";
    const date = format(d.updated);
    return {
      ...d,
      title: d.autoTitle
        ? firstLineTitle(text) || t("library.untitled")
        : d.title,
      group:
        date === today
          ? t("library.today")
          : date === yesterday
            ? t("library.yesterday")
            : date,
      date:
        date === today ? intl.formatTime(d.updated, { timeZone: zone }) : date,
      snippet: text.slice(0, 200),
      searchText: text,
    };
  });
  const doc = data?.documents.find((d) => keyOf(d) === selected);
  const item = documents.find((d) => keyOf(d) === selected);
  const draft = doc ? draftFor(doc) : undefined;
  const thumbnails = useThumbnails(
    doc?.kind === "note" ? (draft?.content ?? "") : "",
    documents,
    data?.documents,
  );
  const trash: TrashEntry[] = (data?.trash ?? []).map((group) => {
    const docs = group.documents.map((d) => ({
      ...d,
      folder: group.folder,
      snippet: "",
      date: "",
      group: "",
    }));
    const base = { ...group, id: String(group.id) };
    return group.kind === "folder"
      ? { ...base, kind: "folder", documents: docs }
      : { ...base, kind: "document", documents: [docs[0]] };
  });
  async function checkConflict() {
    try {
      const next = await load();
      const server = next.documents.find((d) => keyOf(d) === selected);
      if (active.current !== selected || drafts.get(selected) !== draft) return;
      if (server) compare(server);
      else fail(true);
    } catch {
      fail(true);
    }
  }
  function resolve(keep: boolean) {
    if (
      !draft ||
      !latest ||
      keyOf(latest) !== selected ||
      drafts.get(selected) !== draft
    )
      return;
    draft.resolve(latest.content, latest.revision, keep);
    if (keep) void draft.flush();
    else {
      boards.delete(selected);
      resetBoard();
      void refresh().catch(() => fail(true));
    }
    compare(undefined);
  }
  const state = draft?.state ?? "saved";

  if (expired) return null;
  return (
    <>
      <Library
        release={menuRelease(user, cached)}
        onAccountOpen={refreshRelease}
        username={user.username}
        folders={data?.folders.map((f) => f.name) ?? []}
        colors={new Map(data?.folders.map((f) => [f.name, f.color]))}
        documents={documents}
        trash={trash}
        scope={scope}
        query={query}
        selected={item}
        onSelect={open}
        onScope={setScope}
        onSearch={search}
        startPane={selected && selected !== "/" ? "page" : "list"}
        status={
          failed
            ? "error"
            : !data
              ? "loading"
              : pending
                ? "refreshing"
                : undefined
        }
        onRetry={() => void refresh().catch(() => fail(true))}
        onSettings={() => {
          setZoneError(false);
          showSettings(true);
        }}
        onSignOut={() =>
          void flush()
            .then((ok) => (ok ? onLogout() : undefined))
            .catch(() => fail(true))
        }
        onStar={(d) =>
          void mutate("star", { ...identity(d), starred: !d.starred })
        }
        onCreate={(kind, title, folder) => {
          if (kind === "folder")
            void mutate("folder", { name: title }, () => {
              open();
              setScope({ folder: title });
            });
          else
            void mutate("create", { kind, title, folder }, (id) => {
              setScope({ folder: folder! });
              open({ kind, id });
            });
        }}
        actions={{
          renameDocument: (d, title) =>
            void mutate("rename", { ...identity(d), title }),
          moveDocument: (d, folder) =>
            void mutate("move", { ...identity(d), folder }),
          duplicateDocument: (d) =>
            void mutate(
              "duplicate",
              { ...identity(d), title: t("menu.copy", { title: d.title }) },
              (id) => open({ kind: d.kind, id }),
            ),
          deleteDocument: (d) =>
            void mutate("trash", identity(d), () => {
              if (keyOf(d) === selected) open();
            }),
          renameFolder: (folder, name) =>
            void mutate("renameFolder", { folder, name }, () => {
              if ("folder" in scope && scope.folder === folder)
                setScope({ folder: name });
            }),
          changeColor: (folder, color) =>
            void mutate("color", { folder, color }),
          deleteFolder: (folder) =>
            void mutate("trashFolder", { folder }, () => {
              if (item?.folder === folder) open();
              if ("folder" in scope && scope.folder === folder) setScope(all);
            }),
          restore: (g) => void mutate("restore", { id: Number(g.id) }),
          purge: (g) => void mutate("purge", { id: Number(g.id) }),
        }}
        tools={
          doc?.kind === "drawing" ? (
            <DrawingTools state={state} onInsert={() => showInsert(true)} />
          ) : (
            <SaveStatus state={state} />
          )
        }
      >
        {doc && draft && item ? (
          doc.kind === "note" ? (
            <Note
              key={selected}
              title={item.title}
              source={draft.content}
              created={format(doc.created)}
              modified={format(doc.updated)}
              state={state}
              onChange={(value) => draft.edit(value)}
              onRetry={() => void draft.flush()}
              onCompare={checkConflict}
              onImage={async (file) =>
                "/api/attachments/" + (await upload(file))
              }
              resolveImage={(s) =>
                /^\/api\/attachments\/\d+$/.test(s) ? s : ""
              }
              figure={(src) => {
                const target = documents.find(
                  (d) => d.kind === "drawing" && src === "/drawings/" + d.id,
                );
                return target
                  ? {
                      label: target.title,
                      previewURL: thumbnails.get(target.id) ?? "",
                      open: () => open(target),
                    }
                  : undefined;
              }}
            />
          ) : (
            <Board
              key={selected + ":" + boardVersion}
              draft={draft}
              files={board(selected)}
              theme={theme}
              insert={insert}
              close={() => showInsert(false)}
              onCompare={checkConflict}
              documents={documents}
              open={open}
            />
          )
        ) : null}
      </Library>
      {settings && (
        <Settings
          theme={theme}
          timeZone={zone}
          busy={savingZone}
          failed={zoneError}
          onClose={() => showSettings(false)}
          onSave={async (next, appearance) => {
            saveZone(true);
            setZoneError(false);
            try {
              if (next !== zone) await execute("timeZone", { zone: next });
              onThemeChange(appearance);
              setZone(next);
              showSettings(false);
            } catch {
              setZoneError(true);
            } finally {
              saveZone(false);
            }
          }}
        />
      )}
      {latest && keyOf(latest) === selected && draft && (
        <CompareVersions
          draft={draft.content}
          latest={latest.content}
          onClose={() => compare(undefined)}
          onKeep={() => resolve(true)}
          onReload={() => resolve(false)}
        />
      )}
    </>
  );
}
