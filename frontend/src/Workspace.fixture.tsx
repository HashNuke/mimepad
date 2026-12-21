import {
  roots,
  loaded,
  nestedDocs,
  deepFolder,
  deepBranches,
  deepDocs,
} from "./folders.fixture";
import type { Branches } from "./FolderTree";
import { DraftRecovery } from "./WorkspaceMenu";
import { firstLineTitle } from "./noteTitle";
import { useIntl } from "react-intl";
import { useText } from "./i18n";
import { account } from "./mcp.fixture";
import { Settings } from "./Settings";
import { useEffect, useRef, useState } from "react";

import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";

import { Library } from "./Library";
import { SaveStatus } from "./Controls";
import { Note, CompareVersions } from "./Note";
import { BoardInsert, Drawing, DrawingTools } from "./drawings";
import { SignIn } from "./SignIn";

import {
  folderColors,
  type FolderColor,
  type TrashEntry,
  keyOf,
  type LibraryProps,
  type DocumentItem,
  type Scope,
  type SaveState,
} from "./types";
import { docs, folders, markdown, csv } from "./fixtures";
import { diagram, thumbnail } from "./scene.fixture";

const sampleTrash: TrashEntry[] = docs.slice(0, 5).map((doc, i) => {
  const folder = ["Engineering", "Engineering", "Studies", "Archive", "Design"][
    i
  ];
  return {
    id: keyOf(doc),
    kind: "document",
    folder,
    originalFolderId: [
      "deleted-eng",
      "deleted-eng",
      "Research",
      "deleted-archive",
      "Design",
    ][i],
    color: folderColors[i],
    daysRemaining: [31, 30, 17, 8, 1][i],
    documents: [{ ...doc, folder }],
  };
});
export type Demo = {
  nested?: "deep" | "collapsed" | "expanded" | "loading" | "error";
  paginated?: boolean;
  deleted?: "mixed" | "collision";
  initialTrash?: boolean;
  release?: LibraryProps["release"];
  workspaceControl?: (state: SaveState) => {
    control: React.ReactNode;
    page: React.ReactNode;
    dialog: React.ReactNode;
    inbox: { label: string; count: number; open: () => void };
  };
  memory?: {
    folderIds?: Map<string, string>;
    scenes?: Map<string, ReturnType<typeof diagram>>;
    files?: Map<string, ReturnType<ExcalidrawImperativeAPI["getFiles"]>>;
    uploads?: Map<string, string>;
    snapshot?: {
      items: DocumentItem[];
      drafts: Record<string, string>;
      groups: string[];
      trash: TrashEntry[];
      colors: Map<string, FolderColor>;
    };
  };
  canPurge?: boolean;
  settingsOpen?: boolean;
  refreshOnChange?: boolean;
  compareOpen?: boolean;
  initial?: SaveState;
  status?: LibraryProps["status"];
  drawing?: boolean;
  empty?: boolean;
  query?: string;
  insert?: boolean;
  theme?: "light" | "dark";
  pane?: "page" | "nav" | "list";
};
export function Workspace({
  nested,
  deleted,
  initialTrash,
  paginated,
  release,
  workspaceControl,
  memory,
  canPurge,
  settingsOpen,
  refreshOnChange,
  compareOpen,
  initial = "saved",
  status,
  drawing,
  empty,
  query = "",
  insert = false,
  theme,
  pane,
}: Demo) {
  const t = useText(),
    intl = useIntl();
  const [settings, showSettings] = useState(!!settingsOpen);
  const [timeZone, setZone] = useState(
    Intl.DateTimeFormat()
      .resolvedOptions()
      .timeZone.replace(/^UTC$/, "Etc/UTC"),
  );
  const [page, setPage] = useState<"more" | "loading" | "error" | "end">(
    "more",
  );
  const [branches, updateBranches] = useState<Branches>(() =>
    nested === "deep"
      ? deepBranches
      : nested === "expanded"
        ? loaded
        : nested === "loading" || nested === "error"
          ? { Engineering: nested }
          : {},
  );
  function loadChildren(id: string) {
    updateBranches((previous) => ({ ...previous, [id]: "loading" }));
    window.setTimeout(
      () =>
        updateBranches((previous) => ({ ...previous, [id]: loaded[id] ?? [] })),
      650,
    );
  }
  const saved = memory?.snapshot;
  const [items, setItems] = useState(
    saved?.items ??
      (nested === "deep"
        ? deepDocs
        : nested
          ? nestedDocs
          : paginated
            ? Array.from({ length: 2000 }, (_, i) => ({
                ...docs[0],
                id: i + 1,
                title: "Document " + (i + 1),
              }))
            : empty
              ? []
              : deleted
                ? docs.slice(5)
                : docs),
  );
  const [trash, setTrash] = useState<TrashEntry[]>(
    saved?.trash ?? (deleted ? sampleTrash : []),
  );
  const [groups, setGroups] = useState(
    saved?.groups ??
      (empty && memory
        ? ([] as string[])
        : deleted
          ? [
              ...folders.filter((name) => name !== "Engineering"),
              ...(deleted === "collision" ? ["Archive"] : []),
            ]
          : folders),
  );
  const [folderIds] = useState(
    () => memory?.folderIds ?? new Map(groups.map((name) => [name, name])),
  );
  const [colors, setColors] = useState(
    () =>
      saved?.colors ??
      new Map<string, FolderColor>(
        folders.map((name, i) => [name, folderColors[i % folderColors.length]]),
      ),
  );
  const [files] = useState(
    () =>
      memory?.files ??
      new Map<string, ReturnType<ExcalidrawImperativeAPI["getFiles"]>>(),
  );
  const [scope, setScope] = useState<Scope>(
    nested
      ? { folder: nested === "deep" ? deepFolder : "Engineering" }
      : { collection: "All documents" },
  );
  const [search, find] = useState(query);
  const [titleSort, sortByTitle] = useState(false);
  const pageKey = JSON.stringify([scope, search, titleSort]);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => {
    setPage("more");
    return () => window.clearTimeout(timer.current);
  }, [pageKey]);
  const term = search.trim().toLowerCase();
  const [drafts, setDrafts] = useState<Record<string, string>>(
    saved?.drafts ?? {
      "note-7": markdown,
    },
  );
  const matches =
    nested && !term && "folder" in scope
      ? items.filter(
          (d) =>
            d.folder === scope.folder ||
            d.folder.startsWith(scope.folder + "/"),
        )
      : paginated
        ? items.filter((d) =>
            term
              ? d.title.toLowerCase().includes(term) ||
                (d.kind === "note" &&
                  (drafts[keyOf(d)] ?? d.snippet).toLowerCase().includes(term))
              : "folder" in scope
                ? d.folder === scope.folder
                : scope.collection === "All documents" ||
                  (scope.collection === "Favorites"
                    ? d.starred
                    : scope.collection ===
                      (d.kind === "drawing" ? "Drawings" : "Notes")),
          )
        : items;
  if (paginated && titleSort)
    matches.sort((a, b) => a.title.localeCompare(b.title));
  const [load, setLoad] = useState(status);
  useEffect(() => {
    if (!refreshOnChange || load !== "refreshing") return;
    const refresh = window.setTimeout(() => setLoad(undefined), 550);
    return () => window.clearTimeout(refresh);
  }, [refreshOnChange, load, pageKey]);
  const [key, select] = useState(
    !items.length || status === "loading" || status === "error"
      ? ""
      : keyOf(items[drawing ? 1 : 0] ?? items[0]),
  );
  const linkedDrawing = items.find((d) => keyOf(d) === "drawing-7");
  const item = items.find((d) => keyOf(d) === key);
  const [signedIn, login] = useState(true);
  useEffect(() => {
    if (memory) memory.snapshot = { items, groups, drafts, trash, colors };
  }, [memory, items, groups, drafts, trash, colors]);
  const [draftState, setState] = useState(initial);
  const state = initial === "readonly" ? "readonly" : draftState;
  const checkpoint = useRef({ items, drafts });
  const [recovery, recover] = useState<string>();
  useEffect(() => {
    if (state === "saved") checkpoint.current = { items, drafts };
    if (
      state === "readonly" &&
      draftState !== "readonly" &&
      draftState !== "saved"
    ) {
      recover(drafts[key] ?? "");
      setItems(checkpoint.current.items);
      setDrafts(checkpoint.current.drafts);
      setState("readonly");
    }
  }, [state, draftState, items, drafts, key]);
  const [compare, showCompare] = useState(!!compareOpen);
  const [image, setImage] = useState("");
  const [insertOpen, setInsert] = useState(insert);
  const api = useRef<ExcalidrawImperativeAPI | null>(null);
  const [scenes] = useState(
    () =>
      memory?.scenes ??
      new Map<string, ReturnType<typeof diagram>>([
        ["drawing-7", diagram()],
        ["drawing-10", diagram(["Welcome", "Sign in", "Notebook"])],
      ]),
  );
  const [uploads] = useState(
    () => memory?.uploads ?? new Map<string, string>(),
  );
  useEffect(() => {
    if (memory) Object.assign(memory, { uploads, scenes, files, folderIds });
  }, [memory, uploads, scenes, files, folderIds]);
  useEffect(() => {
    let active = true;
    let url = "";
    thumbnail().then((src) => {
      if (active) {
        url = src;
        setImage(src);
      } else URL.revokeObjectURL(src);
    });
    return () => {
      active = false;
      URL.revokeObjectURL(url);
      if (!memory) uploads.forEach((u) => URL.revokeObjectURL(u));
    };
  }, [uploads, memory]);
  useEffect(() => {
    if (state !== "editing" && state !== "saving") return;
    const id = setTimeout(
      () => setState(state === "editing" ? "saving" : "saved"),
      500,
    );
    return () => clearTimeout(id);
  }, [state, drafts]);
  function moveToTrash(folder: string, document?: DocumentItem) {
    const removed = items.filter((d) =>
      document ? keyOf(document) === keyOf(d) : d.folder === folder,
    );
    const originalFolderId = folderIds.get(folder);
    const color = colors.get(folder) ?? "slate";
    const entries: TrashEntry[] = removed.map((doc) => ({
      kind: "document",
      id: crypto.randomUUID(),
      daysRemaining: 31,
      folder,
      originalFolderId,
      color,
      documents: [doc],
    }));
    // Keep the last folder snapshot with all surviving entries, without extending expiry.
    setTrash((all) => [
      ...entries,
      ...all.map((entry) =>
        !document &&
        originalFolderId &&
        entry.originalFolderId === originalFolderId
          ? { ...entry, folder, color }
          : entry,
      ),
    ]);
    setItems(items.filter((d) => !removed.includes(d)));
    if (removed.some((d) => keyOf(d) === key)) {
      select("");
      setState("saved");
    }
  }
  function destination(entry: TrashEntry) {
    for (const [name, id] of folderIds)
      if (id === entry.originalFolderId) return name;
    let name = entry.folder;
    let suffix = 2;
    while (groups.includes(name)) name = entry.folder + " (" + suffix++ + ")";
    return name;
  }
  function removeEntry(entry: TrashEntry) {
    setTrash((all) => all.filter((e) => e.id !== entry.id));
  }
  function open(d: DocumentItem) {
    select(keyOf(d));
    setState(initial === "readonly" ? "readonly" : "saved");
  }
  const latest = markdown + "\n\nUse a separate queue for each account.";
  const source = drafts[key] ?? item?.snippet ?? "";
  function markEdited() {
    if (!["failed", "conflict"].includes(state)) setState("editing");
  }
  function update(value: string) {
    setDrafts((all) => ({ ...all, [key]: value }));
    setItems((all) =>
      all.map((d) =>
        keyOf(d) === key
          ? {
              ...d,
              snippet: value,
              modified: new Date().toISOString(),
              title: d.autoTitle
                ? firstLineTitle(value) || t("library.untitled")
                : d.title,
            }
          : d,
      ),
    );
    markEdited();
  }
  function renderDocument(item: DocumentItem, deletedView: boolean) {
    const key = keyOf(item);
    const viewState = deletedView ? "readonly" : state;
    const source = drafts[key] ?? item.snippet;
    return item.kind === "drawing" ? (
      <Drawing
        viewModeEnabled={viewState === "readonly"}
        key={key}
        theme={theme}
        initialData={{
          elements: scenes.get(key) ?? [],
          files: files.get(key),
          scrollToContent: true,
          appState: {
            zoom: {
              value: (window.innerWidth < 780 ? 0.44 : 0.82) as ReturnType<
                ExcalidrawImperativeAPI["getAppState"]
              >["zoom"]["value"],
            },
          },
        }}
        excalidrawAPI={
          deletedView
            ? undefined
            : (a) => {
                api.current = a;
              }
        }
        onChange={
          deletedView
            ? undefined
            : (elements, _, assets) => {
                files.set(key, assets);
                scenes.set(key, [...elements]);
              }
        }
      />
    ) : (
      <Note
        key={key}
        title={item.title}
        source={source}
        state={viewState}
        created={intl.formatDate(
          item.date === "Just now"
            ? item.id
            : Math.min(
                Date.parse(item.date),
                Date.parse("2026-12-16T18:00:00Z"),
              ),
          {
            timeZone,
            dateStyle: "medium",
          },
        )}
        modified={intl.formatDate(
          item.modified ?? (item.date === "Just now" ? item.id : item.date),
          { timeZone, dateStyle: "medium" },
        )}
        onChange={update}
        onRetry={() => setState("saving")}
        onCompare={() => showCompare(true)}
        figure={(src) =>
          !deletedView && src === "/drawings/7" && linkedDrawing
            ? {
                label: linkedDrawing.title,
                previewURL: image,
                open: () => open(linkedDrawing),
              }
            : undefined
        }
        onImage={async (file) => {
          const src = "/api/attachments/" + Date.now();
          uploads.set(src, URL.createObjectURL(file));
          return src;
        }}
        resolveImage={(src) =>
          uploads.get(src) ?? (src.startsWith("/api/attachments/") ? src : "")
        }
      />
    );
  }
  const spaces = workspaceControl?.(recovery !== undefined ? "failed" : state);
  if (!signedIn) return <SignIn onSubmit={() => login(true)} />;
  if (settings)
    return (
      <Settings
        account={account}
        theme={theme}
        timeZone={timeZone}
        onSave={(zone) => {
          setZone(zone);
          showSettings(false);
        }}
        onClose={() => showSettings(false)}
      />
    );
  return (
    <>
      {spaces?.page}
      {spaces?.dialog}
      <div hidden={!!spaces?.page}>
        <Library
          tree={
            nested
              ? {
                  roots,
                  branches,
                  path: (id) => id.split("/"),
                  onLoad: loadChildren,
                  initialOpen:
                    nested === "collapsed" ? [] : Object.keys(branches),
                }
              : undefined
          }
          release={release}
          pagination={
            paginated
              ? {
                  state: matches.length <= 40 ? "end" : page,
                  resetKey: pageKey,
                  onSort: sortByTitle,
                  next: () => {
                    setPage("loading");
                    timer.current = window.setTimeout(
                      () => setPage(page === "more" ? "error" : "end"),
                      200,
                    );
                  },
                }
              : undefined
          }
          workspaceControl={spaces?.control}
          inbox={spaces?.inbox}
          canPurge={canPurge}
          onSettings={() => showSettings(true)}
          documents={(paginated && page !== "end"
            ? matches.slice(0, 40)
            : matches
          ).map((d) => ({
            ...d,
            searchText: drafts[keyOf(d)],
            group:
              d.group === "Today"
                ? t("library.today")
                : d.group === "Yesterday"
                  ? t("library.yesterday")
                  : t("library.week"),
            date:
              d.date === "Just now"
                ? intl.formatRelativeTime(0, "second", { numeric: "auto" })
                : intl.formatDate(
                    d.date,
                    d.group === "Past 7 days"
                      ? { timeZone, month: "short", day: "numeric" }
                      : { timeZone, hour: "numeric", minute: "2-digit" },
                  ),
          }))}
          folders={groups}
          trash={trash.map((entry) => {
            if (entry.kind === "folder") return entry;
            const doc = entry.documents[0];
            return {
              ...entry,
              documents: [
                {
                  ...doc,
                  folder: entry.folder,
                  searchText: drafts[keyOf(doc)],
                },
              ],
            };
          })}
          trashPreview={{
            initialOpen: initialTrash,
            render: (doc) => renderDocument(doc, true),
            destination,
          }}
          scope={scope}
          selected={item}
          query={search}
          onSearch={(value) => {
            find(value);
            if (refreshOnChange) setLoad("refreshing");
          }}
          onScope={setScope}
          onSelect={open}
          colors={colors}
          actions={
            initial === "readonly"
              ? undefined
              : {
                  renameDocument(d, title) {
                    setItems((all) =>
                      all.map((x) =>
                        keyOf(x) === keyOf(d)
                          ? {
                              ...x,
                              title,
                              autoTitle: false,
                              modified: new Date().toISOString(),
                            }
                          : x,
                      ),
                    );
                    if (keyOf(d) === key) markEdited();
                  },
                  moveDocument(d, folder) {
                    setItems((all) =>
                      all.map((x) =>
                        keyOf(x) === keyOf(d) ? { ...x, folder } : x,
                      ),
                    );
                    if (keyOf(d) === key && "folder" in scope)
                      setScope({ folder });
                  },
                  duplicateDocument(d) {
                    const original = items.find((x) => keyOf(x) === keyOf(d))!;
                    const copy = {
                      ...original,
                      title: t("menu.copy", { title: d.title }),
                      autoTitle: false,
                      id: Date.now(),
                      date: "Just now",
                      modified: new Date().toISOString(),
                      group: "Today",
                    };
                    const src = keyOf(original),
                      dest = keyOf(copy);
                    if (d.kind === "drawing") {
                      scenes.set(dest, structuredClone(scenes.get(src) ?? []));
                      files.set(dest, structuredClone(files.get(src) ?? {}));
                    } else
                      setDrafts((all) => ({
                        ...all,
                        [dest]: all[src] ?? original.snippet,
                      }));
                    setItems((all) => [copy, ...all]);
                    open(copy);
                  },
                  deleteDocument(d) {
                    moveToTrash(d.folder, d);
                  },
                  restore(entry) {
                    const folder = destination(entry);
                    if (!groups.includes(folder)) {
                      folderIds.set(
                        folder,
                        entry.originalFolderId ?? crypto.randomUUID(),
                      );
                      setGroups((all) => [...all, folder]);
                      setColors((old) => new Map(old).set(folder, entry.color));
                    }
                    const restored = { ...entry.documents[0], folder };
                    setItems((all) => [restored, ...all]);
                    removeEntry(entry);
                    find("");
                    setScope({ folder });
                    open(restored);
                  },
                  purge(entry) {
                    const next = { ...drafts };
                    for (const d of entry.documents) {
                      const id = keyOf(d);
                      scenes.delete(id);
                      files.delete(id);
                      delete next[id];
                    }
                    setDrafts(next);
                    removeEntry(entry);
                  },
                  renameFolder(folder, name) {
                    if (folder === name) return;
                    folderIds.set(name, folderIds.get(folder)!);
                    folderIds.delete(folder);
                    setGroups((all) =>
                      all.map((f) => (f === folder ? name : f)),
                    );
                    setItems((all) =>
                      all.map((d) =>
                        d.folder === folder ? { ...d, folder: name } : d,
                      ),
                    );
                    setColors((old) => {
                      const next = new Map(old);
                      next.set(name, old.get(folder) ?? "slate");
                      next.delete(folder);
                      return next;
                    });
                    if ("folder" in scope && scope.folder === folder)
                      setScope({ folder: name });
                  },
                  changeColor(folder, color) {
                    setColors((old) => new Map(old).set(folder, color));
                  },
                  deleteFolder(folder) {
                    moveToTrash(folder);
                    folderIds.delete(folder);
                    setGroups((all) => all.filter((f) => f !== folder));
                    setColors((old) => {
                      const next = new Map(old);
                      next.delete(folder);
                      return next;
                    });
                    if ("folder" in scope && scope.folder === folder)
                      setScope({ collection: "All documents" });
                  },
                }
          }
          onSignOut={() => login(false)}
          username="Mira Patel"
          status={load}
          onRetry={() => {
            setLoad(undefined);
            open(docs[0]);
          }}
          startPane={pane ?? (query || !item ? "list" : "page")}
          onStar={(d) =>
            setItems((all) =>
              all.map((x) =>
                keyOf(x) === keyOf(d) ? { ...x, starred: !x.starred } : x,
              ),
            )
          }
          onCreate={(kind, title, folder) => {
            const group = kind === "folder" ? title : folder!.trim();
            if (!groups.includes(group)) {
              folderIds.set(group, crypto.randomUUID());
              setGroups([...groups, group]);
            }
            setScope({ folder: group });
            find("");
            if (kind === "folder") {
              select("");
              return;
            }
            const doc = {
              kind,
              title: title || t("library.untitled"),
              autoTitle: kind === "note" && !title,
              folder: group,
              id: Date.now(),
              date: "Just now",
              group: "Today",
              snippet: "",
            };
            setItems([doc, ...items]);
            open(doc);
          }}
          tools={
            item?.kind === "note" || state === "readonly" ? (
              <SaveStatus state={state} />
            ) : (
              <DrawingTools state={state} onInsert={() => setInsert(true)} />
            )
          }
        >
          {item && renderDocument(item, false)}
        </Library>
        {recovery !== undefined && (
          <DraftRecovery
            onDownload={() => {
              const a = document.createElement("a");
              a.href = URL.createObjectURL(
                new Blob([recovery], { type: "text/markdown" }),
              );
              a.download = "draft.md";
              a.click();
              setTimeout(() => URL.revokeObjectURL(a.href), 1000);
            }}
            onDiscard={() => recover(undefined)}
          />
        )}
      </div>
      {compare && (
        <CompareVersions
          draft={source}
          latest={latest}
          onClose={() => showCompare(false)}
          onKeep={() => {
            showCompare(false);
            setState("saving");
          }}
          onReload={() => {
            showCompare(false);
            update(latest);
            setState("saved");
          }}
        />
      )}
      {insertOpen && (
        <BoardInsert api={api} source={csv} close={() => setInsert(false)} />
      )}
    </>
  );
}
