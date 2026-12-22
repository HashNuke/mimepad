import type { HeldDrafts } from "./secretSession";
import { useSecretFolders } from "./useSecretFolders";
import type { Link } from "./secretClient";
import {
  useMemo,
  type ReactNode,
  type RefObject,
  useEffect,
  useReducer,
  useState,
  useRef,
} from "react";
import { useIntl } from "react-intl";
import { useFolderTree } from "./useFolderTree";
import type { SubmitFolder } from "./FolderDialog";
import { Library } from "./Library";
import { Note, CompareVersions } from "./Note";
import { type Theme } from "./Settings";
import { DraftRecovery, MissingPage, type Space } from "./WorkspaceMenu";
import { Skeleton, SaveStatus } from "./Controls";
import { drawingIds, DrawingTools } from "./drawings";
import { Board, BoardFiles, useThumbnails } from "./Board";
import { useText } from "./i18n";
import { keyOf, type DocumentItem, type Scope, type TrashEntry } from "./types";
import {
  captureSession,
  request,
  menuRelease,
  notebook,
  RequestError,
  type Notebook,
  type Summary,
  type User,
  type Snapshot,
  type DocumentRecord,
} from "./api";
import { Draft } from "./draft";
import { firstLineTitle } from "./noteTitle";

const all: Scope = { collection: "All documents" };
type Identity = Pick<DocumentItem, "kind" | "id">;
const identity = ({ kind, id }: Identity) => ({ kind, id });

export function Workspace({
  user,
  onRole,
  settingsFailed,
  dismissError,
  space,
  initial,
  initialDocument,
  initialSecret,
  held,
  workspaceControl,
  inbox,
  beforeLeave,
  expired,
  onLogout,
  theme,
}: {
  user: User;
  onRole: (role: Snapshot["role"]) => void;
  settingsFailed: boolean;
  dismissError: () => void;
  space: Space;
  initial: Snapshot;
  initialDocument?: DocumentRecord;
  initialSecret?: Link;
  held: HeldDrafts;
  workspaceControl: ReactNode;
  inbox: { label: string; count: number; open: () => void };
  beforeLeave: RefObject<() => Promise<boolean>>;
  theme: Theme;
  expired: boolean;
  onLogout: () => Promise<void>;
}) {
  const t = useText(),
    intl = useIntl();
  const api = useMemo(() => notebook(space.id), [space.id]);
  const { execute, upload } = api;
  const [data, setData] = useState<Snapshot>(initial);
  const [record, setRecord] = useState(initialDocument);
  const [missing, deny] = useState(false);
  const [recovery, recover] = useState<string>();
  const [sort, setSort] = useState(false);
  const [more, setMore] = useState<"loading" | "error">();
  const [filtering, filter] = useState(false);
  const viewer = space.role === "viewer" || data.role === "viewer";
  useEffect(() => {
    if (!expired && space.role !== data.role) void refresh();
  }, [space.role, expired]);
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
  const [scoped, setScoped] = useState(false);
  const [query, search] = useState("");
  const [scope, setScope] = useState<Scope>(all);
  const [selected, select] = useState(
    initialDocument ? keyOf(initialDocument) : "",
  );
  const active = useRef(selected);
  active.current = selected;
  const [boardVersion, resetBoard] = useReducer((v) => v + 1, 0);
  const [verified, verify] = useState(user.session);
  const [offline, setOffline] = useState(false);
  const [retry, again] = useState(0);
  const checking = verified !== user.session;
  const suspended = useRef(expired);
  suspended.current = expired || checking;
  const readonly = useRef(viewer);
  readonly.current = viewer;
  const zone =
    user.timeZone ??
    Intl.DateTimeFormat()
      .resolvedOptions()
      .timeZone.replace(/^UTC$/, "Etc/UTC");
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
      files = new BoardFiles(api);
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
          if (suspended.current || readonly.current)
            throw new Error("Session expired");
          const check = captureSession();
          const body =
            doc.kind === "drawing" ? await board(key).pack(content) : content;
          if (
            suspended.current ||
            readonly.current ||
            drafts.get(key) !== draft
          )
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
                documents: current.documents.map((d) =>
                  keyOf(d) !== key
                    ? d
                    : {
                        ...d,
                        revision: saved.revision,
                        snippet: body.slice(0, 200),
                        updated: Date.now(),
                      },
                ),
              },
          );
          setRecord((current) =>
            current && keyOf(current) === key
              ? { ...current, revision: saved.revision, content: body }
              : current,
          );
          return saved.revision;
        },
        redraw,
      );
      drafts.set(key, draft);
    }
    return draft;
  }
  const params = {
    ...scope,
    query,
    scoped: String(scoped),
    title: String(sort),
  };
  const filterKey = JSON.stringify(params);
  const previous = useRef(filterKey);
  const paging = useRef(false);
  const navigationDirty = useRef(false);
  const reading = useRef<AbortController | null>(null);
  useEffect(
    () => () => {
      reading.current?.abort();
    },
    [api, user.session, expired],
  );
  async function refresh(append = false, navigation = !append) {
    if (append && paging.current) return;
    const ticket = ++serial.current;
    reading.current?.abort();
    const controller = new AbortController();
    reading.current = controller;
    paging.current = append;
    if (append) setMore("loading");
    else {
      setMore(undefined);
      filter(true);
    }
    try {
      const includeRoots = navigation || navigationDirty.current;
      const next = await api.page(
        params,
        append ? data.cursor : null,
        includeRoots,
        controller.signal,
      );
      if (ticket !== serial.current) return;
      if (append && next.role !== data.role) {
        if (next.role !== space.role) onRole(next.role);
        setData((current) => ({ ...current, role: next.role }));
        await refresh(false, true);
        return;
      }
      if (includeRoots) navigationDirty.current = false;
      if (next.role !== space.role) onRole(next.role);
      setData((current) => {
        const page = includeRoots
          ? next
          : { ...next, folders: current.folders };
        if (!append || next.role !== current.role) return page;
        const seen = new Set(current.documents.map(keyOf));
        return {
          ...page,
          documents: [
            ...current.documents,
            ...next.documents.filter((d) => !seen.has(keyOf(d))),
          ],
        };
      });
      setMore(undefined);
      fail(false);
    } catch {
      if (ticket === serial.current) {
        if (append) setMore("error");
        else fail(true);
      }
    } finally {
      if (ticket === serial.current) {
        filter(false);
        paging.current = false;
      }
    }
  }
  useEffect(() => {
    if (previous.current === filterKey) return;
    previous.current = filterKey;
    void refresh(false, false);
  }, [filterKey]);
  useEffect(() => {
    if (!viewer) return;
    trashTicket.current++;
    setDeleted([]);
    if (record?.trashId) deny(true);
    for (const [key, d] of drafts) {
      if (d.state !== "saved") recover(d.content);
      d.dispose();
      drafts.delete(key);
    }
    resetBoard();
  }, [viewer]);
  const loadTicket = useRef(0);
  const previousSlug = useRef(space.slug);
  useEffect(() => {
    if (expired) {
      loadTicket.current++;
      serial.current++;
      trashTicket.current++;
      return;
    }
    if (!checking && previousSlug.current === space.slug) return;
    let live = true;
    const ticket = ++loadTicket.current;
    serial.current++;
    setOffline(false);
    void Promise.all([
      api.load(params),
      record ? api.read(record.kind, record.id) : undefined,
    ])
      .then(([page, fresh]) => {
        if (!live || ticket !== loadTicket.current) return;
        if (checking) {
          for (const [key, d] of drafts)
            if (d.state === "saved") {
              d.dispose();
              drafts.delete(key);
              boards.delete(key);
            }
          compare(undefined);
          setDeleted([]);
          setFigures([]);
          resetBoard();
        }
        previousSlug.current = space.slug;
        if (page.role !== space.role) onRole(page.role);
        setData(page);
        filter(false);
        setMore(undefined);
        paging.current = false;
        setRecord(fresh);
        history.replaceState(null, "", fresh?.url ?? page.address);
        verify(user.session);
      })
      .catch((e) => {
        if (!live || ticket !== loadTicket.current) return;
        if (e instanceof RequestError && e.status === 404) {
          for (const d of drafts.values()) d.dispose();
          drafts.clear();
          boards.clear();
          compare(undefined);
          recover(undefined);
          setRecord(undefined);
          setFigures([]);
          setDeleted([]);
          setData((old) => ({
            ...old,
            documents: [],
            trash: [],
            folders: [],
            trashCount: 0,
            more: false,
          }));
          deny(true);
          verify(user.session);
        } else if (checking) setOffline(true);
        else fail(true);
      });
    return () => {
      live = false;
    };
  }, [expired, user.session, space.slug, retry]);

  async function open(target?: Identity & { url?: string }, navigate = true) {
    const ticket = ++loadTicket.current;
    function restoreHistory() {
      if (!navigate && ticket === loadTicket.current)
        history.replaceState(null, "", record?.url ?? data.address);
    }
    if (!(await flush()) || ticket !== loadTicket.current) {
      restoreHistory();
      return;
    }
    try {
      const next = target ? await api.read(target.kind, target.id) : undefined;
      if (
        ticket !== loadTicket.current ||
        suspended.current ||
        !(await flush()) ||
        ticket !== loadTicket.current
      ) {
        restoreHistory();
        return;
      }
      const key = next ? keyOf(next) : "";
      if (
        next &&
        drafts.get(key)?.state === "saved" &&
        drafts.get(key)?.revision !== next.revision
      ) {
        drafts.get(key)?.dispose();
        drafts.delete(key);
        boards.delete(key);
        resetBoard();
      }
      if (navigate) history.pushState(null, "", next?.url ?? data.address);
      if (missing) void refresh();
      select(key);
      setRecord(next);
      compare(undefined);
      showInsert(false);
      deny(false);
    } catch (e) {
      if (ticket === loadTicket.current) {
        if (e instanceof RequestError && e.status === 404) deny(true);
        else {
          restoreHistory();
          fail(true);
        }
      }
    }
  }
  const secrets = useSecretFolders({
    enabled: !!space.personal && !viewer && !expired && !checking,
    ws: space.id,
    base: data.address,
    user,
    theme,
    initial: initialSecret,
    held,
    ordinary: flush,
    enter: () => {
      loadTicket.current++;
      select("");
      setRecord(undefined);
      compare(undefined);
      showInsert(false);
      deny(false);
    },
    error: () => fail(true),
  });
  const secretRef = useRef(secrets.session);
  secretRef.current = secrets.session;
  const currentSlug = useRef(space.slug);
  currentSlug.current = space.slug;
  const onHistory = useRef(open);
  onHistory.current = open;
  useEffect(() => {
    const pop = () => {
      if (
        suspended.current ||
        location.pathname.split("/")[2] !== currentSlug.current
      )
        return;
      if (secretRef.current.folder) {
        secretRef.current.lock();
        location.reload();
        return;
      }
      const match = location.pathname.match(/\/(notes|drawings)\/(\d+)$/);
      void onHistory.current(
        match
          ? {
              kind: match[1] === "notes" ? "note" : "drawing",
              id: Number(match[2]),
            }
          : undefined,
        false,
      );
    };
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
  async function leaveWorkspace() {
    if (!(await flush()) || !(await secrets.session.flush())) return false;
    secrets.session.lock();
    return true;
  }
  beforeLeave.current = leaveWorkspace;
  async function flush() {
    if (recovery !== undefined) return false;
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
    const at = loadTicket.current;
    const valid = () =>
      !suspended.current &&
      at === loadTicket.current &&
      selected === active.current;
    const filterAt = previous.current;
    changing.current = true;
    setPending(true);
    try {
      if (!(await flush()) || suspended.current) return;
      const result = await execute(op, body);
      if (filterAt === previous.current) await refresh();
      if (!valid()) return;
      if (after) after(result.id);
      if (record && ["rename", "move", "renameFolder"].includes(op)) {
        const updated = await api.read(record.kind, record.id);
        if (valid()) setRecord(updated);
      }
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
  function display(d: Summary | DocumentRecord): DocumentItem {
    const draft = drafts.get(keyOf(d));
    const text =
      d.kind === "note"
        ? (draft?.content ?? ("content" in d ? d.content : d.snippet))
        : "";
    const date = format(d.updated);
    return {
      ...d,
      title:
        d.autoTitle && (draft || "content" in d)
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
  }
  const documents = data.documents.map(display);
  const doc = record && !record.trashId ? record : undefined;
  const item = doc ? display(doc) : undefined;
  const draft = doc ? draftFor(doc) : undefined;
  const [figures, setFigures] = useState<DocumentRecord[]>([]);
  const markdown = doc?.kind === "note" ? (draft?.content ?? "") : "";
  const ids = drawingIds(markdown).join(",");
  useEffect(() => {
    let live = true;
    if (!ids) {
      setFigures([]);
      return;
    }
    void Promise.all(
      ids
        .split(",")
        .map((id) => api.read("drawing", Number(id)).catch(() => undefined)),
    ).then((items) => {
      if (live)
        setFigures(items.filter((d) => !!d && !d.trashId) as DocumentRecord[]);
    });
    return () => {
      live = false;
    };
  }, [ids, api, verified]);
  const thumbnails = useThumbnails(
    api,
    markdown,
    [...documents, ...figures.flatMap((f) => f.cards ?? [])],
    figures,
  );
  const [deleted, setDeleted] = useState<Snapshot["trash"]>([]);
  const [trashState, trashStatus] = useState<
    "loading" | "error" | "more" | "end"
  >("loading");
  const trashParams = useRef({ query: "", title: false });
  const trashTicket = useRef(0);
  async function loadTrash(query: string, title: boolean, offset = 0) {
    const ticket = ++trashTicket.current;
    trashParams.current = { query, title };
    if (!offset) setDeleted([]);
    trashStatus("loading");
    try {
      const result = await api.load({
        navigation: "false",
        collection: "Trash",
        query,
        title: String(title),
        offset,
        focus: initialDocument?.trashId ?? 0,
      });
      if (ticket !== trashTicket.current) return;
      if (result.role !== space.role) onRole(result.role);
      setDeleted((current) =>
        offset ? [...current, ...result.trash] : result.trash,
      );
      trashStatus(result.trashMore ? "more" : "end");
    } catch {
      if (ticket === trashTicket.current) trashStatus("error");
    }
  }
  const trash: TrashEntry[] = deleted.map((group) => {
    const docs = group.documents.map((d) => ({
      ...d,
      folder: group.folder,
      snippet: d.snippet,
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
      if (!doc) return;
      const server = await api.read(doc.kind, doc.id);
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
      setRecord(latest);
      void refresh();
    }
    compare(undefined);
  }
  const tree = useFolderTree(
    api,
    JSON.stringify([user.session, viewer, expired]),
    data.folders,
    data.documents,
    record,
  );
  const submit: SubmitFolder = async (change, signal) => {
    if (changing.current || suspended.current || readonly.current)
      return "failed";
    const current = loadTicket.current;
    changing.current = true;
    setPending(true);
    try {
      if (
        !(await flush()) ||
        signal.aborted ||
        suspended.current ||
        current !== loadTicket.current
      )
        return "failed";
      const { destination: parent, name } = change;
      const source = "folder" in change ? change.folder : null;
      const previousParent = source ? tree.parentOf(source) : null;
      const action = change.action;
      const result = await (change.action === "moveDocument"
        ? execute(
            "move",
            { ...identity(change.document), folder: parent },
            signal,
          )
        : action === "create"
          ? execute(
              parent === null ? "folder" : "subfolder",
              parent === null ? { name } : { name, parent },
              signal,
            )
          : action === "rename"
            ? execute("renameFolder", { folder: source, name }, signal)
            : action === "move"
              ? execute("moveFolder", { folder: source, parent }, signal)
              : execute("trashFolder", { folder: source }, signal));
      if (suspended.current) return;
      const folder = result.folder ?? parent;
      const before = source ? tree.path(source) : [];
      const deleted = (id: string) =>
        action === "delete" &&
        before.length > 0 &&
        before.every((segment, i) => tree.path(id)[i] === segment);
      if (action !== "moveDocument") {
        navigationDirty.current = true;
        if (folder && action !== "delete") {
          const path = parent ? tree.path(parent) : [];
          tree.remember(folder, [
            ...path,
            action === "move" ? before.at(-1)! : name,
          ]);
        }
        // Reconcile committed writes even if the user dismisses the dialog
        // while the follow-up reads are in flight.
        void tree.reload(
          [previousParent, parent],
          action === "delete" || (source && source !== folder) ? source : null,
        );
      }
      if (current !== loadTicket.current) {
        if (previous.current === filterKey) void refresh();
        return;
      }
      const preserve =
        action === "delete" && !("folder" in scope && deleted(scope.folder));
      const next: Scope = preserve ? scope : folder ? { folder } : all;
      if (action === "delete" && "folder" in next)
        tree.remember(next.folder, tree.path(next.folder));
      const unchanged =
        JSON.stringify(next) === JSON.stringify(scope) && !query && !scoped;
      setScoped(false);
      setScope(next);
      search("");
      if (unchanged) void refresh();
      if (action === "create" || (record && deleted(record.folder)))
        void open();
      else if (record && action !== "delete") void open(record, false);
    } catch (error) {
      if (signal.aborted) {
        tree.invalidate();
        if (!suspended.current) void refresh();
        return;
      }
      return error instanceof RequestError && error.status === 409
        ? "duplicate"
        : "failed";
    } finally {
      changing.current = false;
      setPending(false);
    }
  };
  const state = viewer ? "readonly" : (draft?.state ?? "saved");
  if (expired) return null;
  if (checking)
    return offline ? (
      <button onClick={() => again(retry + 1)}>{t("shared.retry")}</button>
    ) : (
      <Skeleton label={t("library.load")} />
    );
  if (missing) return <MissingPage onHome={() => location.assign("/")} />;
  function destination(entry: TrashEntry) {
    if (entry.destination?.length) return entry.destination.join(" › ");
    if (entry.path && entry.path.length > 1) return entry.path.join(" › ");
    const folder = data.folders.find(
      (f) => f.identity === entry.originalFolderId,
    );
    if (folder) return folder.name;
    let name = entry.folder,
      i = 2;
    while (data.folders.some((f) => f.name === name))
      name = entry.folder + " (" + i++ + ")";
    return name;
  }

  return (
    <>
      {recovery !== undefined && (
        <DraftRecovery
          onDownload={() => {
            const url = URL.createObjectURL(
              new Blob([recovery], { type: "text/plain" }),
            );
            const a = document.createElement("a");
            a.href = url;
            a.download =
              doc?.kind === "drawing" ? "draft.excalidraw" : "draft.md";
            a.click();
            setTimeout(() => URL.revokeObjectURL(url), 1000);
          }}
          onDiscard={() => {
            recover(undefined);
            const ticket = ++loadTicket.current;
            if (record)
              void api
                .read(record.kind, record.id)
                .then((next) => {
                  if (
                    ticket === loadTicket.current &&
                    !suspended.current &&
                    readonly.current &&
                    drafts.get(selected)?.state === "saved"
                  ) {
                    drafts.get(selected)?.dispose();
                    drafts.delete(selected);
                    setRecord(next);
                    resetBoard();
                  }
                })
                .catch(() => {
                  if (ticket === loadTicket.current) fail(true);
                });
          }}
        />
      )}
      <Library
        panel={secrets.panel}
        tree={{ ...tree, scoped, onScoped: setScoped, submit }}
        workspaceControl={workspaceControl}
        inbox={inbox}
        canPurge={space.role === "admin" && data.role === "admin"}
        pagination={{
          state: more ?? (data.more ? "more" : "end"),
          resetKey: filterKey,
          next: () => void refresh(true),
          onSort: setSort,
        }}
        trashPreview={{
          count: data.trashCount,
          browse: loadTrash,
          state: trashState,
          next: () =>
            void loadTrash(
              trashParams.current.query,
              trashParams.current.title,
              deleted.length,
            ),
          initialOpen: !!initialDocument?.trashId,
          initialId: initialDocument?.trashId?.toString(),
          path: (entry) => entry.path ?? [entry.folder],
          destination,
          render: (d) => (
            <Deleted
              key={keyOf(d)}
              item={d}
              api={api}
              theme={theme}
              format={format}
            />
          ),
        }}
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
        onScope={(next) => {
          setScoped(false);
          setScope(next);
        }}
        onSearch={search}
        startPane={selected && selected !== "/" ? "page" : "list"}
        status={
          failed || settingsFailed
            ? "error"
            : !data
              ? "loading"
              : pending || filtering
                ? "refreshing"
                : undefined
        }
        onRetry={() => {
          dismissError();
          void refresh();
        }}
        onSettings={() => {
          void leaveWorkspace()
            .then((ok) => {
              if (ok && !suspended.current) location.assign("/settings");
            })
            .catch(() => fail(true));
        }}
        onSignOut={() =>
          void leaveWorkspace()
            .then((ok) => (ok ? onLogout() : undefined))
            .catch(() => fail(true))
        }
        onStar={(d) =>
          void mutate("star", { ...identity(d), starred: !d.starred })
        }
        onCreate={(kind, title, folder) => {
          setScoped(false);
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
        actions={
          viewer
            ? undefined
            : {
                renameDocument: (d, title) =>
                  void mutate("rename", { ...identity(d), title }),
                moveDocument: (d, folder) =>
                  void mutate("move", { ...identity(d), folder }),
                duplicateDocument: (d) =>
                  void mutate(
                    "duplicate",
                    {
                      ...identity(d),
                      title: t("menu.copy", { title: d.title }),
                    },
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
                  void mutate(
                    "color",
                    { folder, color },
                    () => void tree.reload([tree.parentOf(folder)], null),
                  ),
                deleteFolder: (folder) =>
                  void mutate("trashFolder", { folder }, () => {
                    if (item?.folder === folder) open();
                    if ("folder" in scope && scope.folder === folder)
                      setScope(all);
                  }),
                restore: (g) =>
                  void mutate("restore", { id: Number(g.id) }, () => {
                    tree.invalidate();
                    setScoped(false);
                    setScope(all);
                    search("");
                    void open(g.documents[0]);
                  }),
                purge: (g) =>
                  void mutate("purge", { id: Number(g.id) }, () => {
                    history.replaceState(null, "", data.address);
                    void loadTrash(
                      trashParams.current.query,
                      trashParams.current.title,
                    );
                  }),
              }
        }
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
              links={doc.links}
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
              resolveImage={(s) => api.resolveImage(s)}
              figure={(src) => {
                const target = figures.find(
                  (d) =>
                    d.kind === "drawing" &&
                    (src === "/drawings/" + d.id ||
                      src === d.url ||
                      src === new URL(d.url).pathname),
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
              readonly={viewer}
              documents={[...(doc.cards ?? []), ...documents]}
              open={open}
            />
          )
        ) : null}
      </Library>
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

function Deleted({
  item,
  api,
  theme,
  format,
}: {
  item: DocumentItem;
  api: Notebook;
  theme: Theme;
  format: (n: number) => string;
}) {
  const t = useText();
  const [record, set] = useState<DocumentRecord>();
  const [failed, fail] = useState(false);
  const [files] = useState(() => new BoardFiles(api));
  useEffect(() => {
    let live = true;
    void api
      .read(item.kind, item.id)
      .then((doc) => {
        if (live) set(doc);
      })
      .catch(() => {
        if (live) fail(true);
      });
    return () => {
      live = false;
    };
  }, [api, item.kind, item.id]);
  const draft = useMemo(
    () =>
      record
        ? new Draft(
            record.content,
            record.revision,
            async () => record.revision,
            () => {},
          )
        : undefined,
    [record],
  );
  if (failed) return <MissingPage onHome={() => location.assign("/")} />;
  if (!record || !draft) return <Skeleton label={t("library.load")} />;
  return record.kind === "drawing" ? (
    <Board
      readonly
      draft={draft}
      files={files}
      theme={theme}
      insert={false}
      close={() => {}}
      onCompare={() => {}}
      documents={record.cards ?? []}
      open={(doc) => {
        if (doc.url) location.assign(doc.url);
      }}
    />
  ) : (
    <Note
      title={record.title}
      links={record.links}
      source={record.content}
      created={format(record.created)}
      modified={format(record.updated)}
      state="readonly"
      onChange={() => {}}
      onRetry={() => {}}
      onCompare={() => {}}
      onImage={() => ""}
      resolveImage={(s) => api.resolveImage(s)}
    />
  );
}
