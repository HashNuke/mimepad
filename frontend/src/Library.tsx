import {
  FolderDialog,
  type FolderBrowser,
  type CreateSecret,
  type FolderRequest,
  type SubmitFolder,
} from "./FolderDialog";
import { FolderTree } from "./FolderTree";
import { DetailTip } from "./DetailTip";
import { defaultRangeExtractor, useVirtualizer } from "@tanstack/react-virtual";
import { Trash, TrashBrowser, type TrashPreview } from "./Trash";
import { EntryContent } from "./EntryContent";
import { ItemMenu, ItemDialog, type ItemDialogState } from "./ItemMenu";
import styles from "./Library.module.css";
import { useText } from "./i18n";
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowRight,
  ArrowUpRight,
  CircleArrowUp,
  PanelLeft,
  Trash2,
  Plus,
  ChevronDown,
  Search,
  Files,
  FileText,
  PenTool,
  Star,
  FolderClosed,
  FolderPlus,
  ChevronsUpDown,
  ArrowDownWideNarrow,
  LogOut,
  Mail,
  Settings,
  ChevronRight,
  Maximize2,
  Minimize2,
  ArrowLeft,
  X,
  Menu,
  RotateCw,
} from "lucide-react";
import {
  DocumentActionSlot,
  Brand,
  IconButton,
  Modal,
  Skeleton,
} from "./Controls";
import { keyOf, type Kind, type LibraryProps } from "./types";

const collections = {
  "All documents": Files,
  Notes: FileText,
  Drawings: PenTool,
  Favorites: Star,
};
const formats = { note: "note", drawing: "drawing", folder: "folder" };
const glyphs = { note: FileText, drawing: PenTool, folder: FolderPlus };
export type LibraryPanel = {
  secretNames: string[];
  active: boolean;
  onLeave: (next: () => void) => void;
  createSecret: CreateSecret;
  createDocument: (kind: "note" | "drawing", show: () => void) => void;
  rows: (open: () => void) => ReactNode;
  render: (nav: {
    showFolders: ReactNode;
    list: () => void;
    page: () => void;
  }) => ReactNode;
  dialog?: ReactNode;
};

export function Library({
  panel,
  tree,
  folders,
  trash,
  trashPreview,
  documents,
  selected,
  query,
  onSearch,
  scope,
  onScope,
  onCreate,
  onSelect,
  actions,
  colors,
  onRetry,
  onStar,
  onSettings,
  onSignOut,
  username,
  status,
  children,
  tools,
  release,
  pagination,
  onAccountOpen,
  workspaceControl,
  inbox,
  canPurge = true,
  startPane = "page",
}: LibraryProps & {
  tree?: FolderBrowser & {
    generation?: number;
    submit: SubmitFolder;
    scoped: boolean;
    onScoped: (enabled: boolean) => void;
  };
  panel?: LibraryPanel;
  children: ReactNode;
  trashPreview?: TrashPreview;
  tools?: ReactNode;
  workspaceControl?: ReactNode;
  inbox?: { label: string; count: number; open: () => void };
  canPurge?: boolean;
  startPane?: "page" | "list" | "nav";
}) {
  const t = useText();
  const labels = {
    "All documents": t("library.all"),
    Notes: t("library.notes"),
    Drawings: t("library.drawings"),
    Favorites: t("library.favorites"),
  };
  const portal = useRef<HTMLDivElement>(null);
  const [sourceSlot, setSourceSlot] = useState<HTMLDivElement | null>(null);
  const [folderDialog, setFolderDialog] = useState<FolderRequest>();
  const [dialog, setDialog] = useState<ItemDialogState>();
  const [pane, setPane] = useState(startPane);
  const [collapsed, collapse] = useState(false);
  const [focus, expand] = useState(false);
  const [menu, setMenu] = useState<"new" | "account" | "sort">();
  const [sort, setSort] = useState("Recently edited");
  const [create, setCreate] = useState<Kind | "folder">();
  const [name, rename] = useState("");
  const [folder, choose] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const accountButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!actions) {
      setMenu((current) => (current === "new" ? undefined : current));
      setCreate(undefined);
      setFolderDialog(undefined);
      setDialog(undefined);
    }
  }, [actions]);
  const title = "folder" in scope ? scope.folder : scope.collection;
  function open(kind: NonNullable<typeof create>, destination?: string) {
    setMenu(undefined);
    if (tree && kind === "folder") {
      setFolderDialog({ action: "create", parent: destination ?? null });
      return;
    }
    rename("");
    choose(
      destination ?? ("folder" in scope ? scope.folder : (folders[0] ?? "")),
    );
    if (kind === "note" && (destination || "folder" in scope)) {
      showTrash(false);
      onCreate(
        kind,
        "",
        destination ?? ("folder" in scope ? scope.folder : ""),
      );
      setPane("page");
      return;
    }
    setCreate(kind);
  }
  useEffect(() => {
    const close = (e: Event) => {
      if (!(e.target as Element).closest(`.${styles.pop}`)) setMenu(undefined);
    };
    const key = (e: KeyboardEvent) => {
      if (
        e.defaultPrevented ||
        e.isComposing ||
        input.current?.closest("[hidden]")
      )
        return;
      if (e.key === "Escape") setMenu(undefined);
      if (panel?.active || menu) return;
      if (
        !document.querySelector("dialog[open]") &&
        !e.altKey &&
        !e.shiftKey &&
        (navigator.platform.includes("Mac")
          ? e.metaKey && !e.ctrlKey
          : e.ctrlKey && !e.metaKey) &&
        !(
          e.target instanceof Element &&
          e.target.closest(
            'input,textarea,select,[contenteditable]:not([contenteditable="false"]),[role="textbox"],[role="menu"],.board',
          )
        ) &&
        e.key.toLowerCase() === "k" &&
        !create
      ) {
        e.preventDefault();
        expand(false);
        collapse(false);
        setPane("list");
        requestAnimationFrame(() => input.current?.focus());
      }
    };
    document.addEventListener("keydown", key);
    document.addEventListener("click", close);
    return () => {
      document.removeEventListener("keydown", key);
      document.removeEventListener("click", close);
    };
  }, [create, panel?.active, menu]);
  const [trashOpen, showTrash] = useState(!!trashPreview?.initialOpen);
  const [trashQuery, searchTrash] = useState("");
  const [trashSort, sortTrash] = useState("Recently edited");
  const browsing = !!(actions && trashOpen && trashPreview);
  const filter = browsing ? trashQuery : query;
  const search = browsing ? searchTrash : onSearch;
  const order = browsing ? trashSort : sort;
  const term = filter.trim().toLowerCase();
  const count = trashPreview?.count ?? trash.length;
  useEffect(() => {
    if (browsing) trashPreview?.browse?.(term, order === "Title");
  }, [browsing, term, order]);
  const visible = browsing
    ? []
    : pagination || (tree && !term && "folder" in scope)
      ? pagination
        ? documents
        : documents.slice()
      : documents.filter((d) =>
          term
            ? d.title.toLowerCase().includes(term) ||
              (d.kind === "note" &&
                (d.searchText ?? d.snippet).toLowerCase().includes(term))
            : "folder" in scope
              ? d.folder === scope.folder
              : scope.collection === "All documents" ||
                (scope.collection === "Favorites"
                  ? d.starred
                  : scope.collection ===
                    (d.kind === "note" ? "Notes" : "Drawings")),
        );
  if (!pagination && sort === "Title")
    visible.sort((a, b) => a.title.localeCompare(b.title));
  const results = useRef<HTMLDivElement>(null);
  const [focusedIndex, setFocusedIndex] = useState<number>();
  const rows = useVirtualizer({
    rangeExtractor: (range) => {
      const indexes = defaultRangeExtractor(range);
      if (
        focusedIndex !== undefined &&
        focusedIndex < range.count &&
        !indexes.includes(focusedIndex)
      ) {
        indexes.push(focusedIndex);
        indexes.sort((a, b) => a - b);
      }
      return indexes;
    },
    count: pagination ? visible.length : 0,
    getScrollElement: () => results.current,
    estimateSize: () => 110,
    getItemKey: (index) => keyOf(visible[index]),
    overscan: 8,
    enabled: !!pagination && !browsing,
  });
  const windowRows = rows.getVirtualItems();
  const last = rows.range?.endIndex;
  const keyboardLoad = useRef<
    { index: number; button: HTMLButtonElement } | undefined
  >(undefined);
  const reset = useRef(pagination?.resetKey);
  useEffect(() => {
    const pending = keyboardLoad.current;
    if (!pending || pending.index >= visible.length) return;
    if (
      pending.button !== document.activeElement ||
      reset.current !== pagination?.resetKey
    ) {
      keyboardLoad.current = undefined;
      return;
    }
    const first = results.current?.querySelector<HTMLButtonElement>(
      `[data-index="${pending.index}"] button.${styles.entry}`,
    );
    if (first) {
      first.focus();
      keyboardLoad.current = undefined;
    } else rows.scrollToIndex(pending.index, { align: "start" });
  });
  useEffect(() => {
    keyboardLoad.current = undefined;
    if (pagination && results.current) results.current.scrollTop = 0;
  }, [pagination?.resetKey]);
  useEffect(() => {
    if (
      reset.current === pagination?.resetKey &&
      !status &&
      pagination?.state === "more" &&
      last !== undefined &&
      last >= visible.length - 4
    )
      pagination.next();
    if (!results.current?.scrollTop && (windowRows[0]?.index ?? 0) === 0)
      reset.current = pagination?.resetKey;
  }, [last, pagination, visible.length, status]);
  const leavePanel = (next: () => void) =>
    panel?.active ? panel.onLeave(next) : next();
  const go = (s: typeof scope) =>
    leavePanel(() => {
      showTrash(false);
      onScope(s);
      onSearch("");
      setPane("list");
      expand(false);
      collapse(false);
    });
  const invalidFolder = (s: string) => s.startsWith(".") || s.includes("/");
  const invalid =
    (!tree || !tree.roots.length) &&
    invalidFolder((create === "folder" ? name : folder).trim());
  const duplicate = create === "folder" && folders.includes(name.trim());
  const toggle = (m: typeof menu) => setMenu(menu === m ? undefined : m);
  const scopedSearch = tree?.scoped && "folder" in scope;
  const folderPath =
    tree && !browsing && !term && "folder" in scope
      ? tree.path(scope.folder)
      : [];
  const documentPath = tree && selected ? tree.path(selected.folder) : [];
  const showFolders = (
    <IconButton
      label={t("library.show")}
      className={"icon " + styles.railToggle}
      onClick={() => {
        collapse(false);
        setPane("nav");
      }}
    >
      <Menu />
    </IconButton>
  );
  const header = (
    <div className={styles.indexHead}>
      <div className="row">
        {showFolders}
        {folderPath.length > 1 && (
          <>
            <DetailTip
              label={t("tree.folderPath")}
              triggerContent="…"
              detail={folderPath.join(" / ")}
            />
            <ChevronRight className={styles.separator} aria-hidden />
          </>
        )}
        <h2 className="truncate">
          {browsing
            ? t("trash.title")
            : term
              ? t("library.results")
              : "folder" in scope
                ? (folderPath.at(-1) ?? scope.folder)
                : labels[scope.collection]}
        </h2>
        <div className={styles.pop}>
          <IconButton
            label={t("library.sort")}
            aria-expanded={menu === "sort"}
            onClick={() => toggle("sort")}
          >
            <ArrowDownWideNarrow />
          </IconButton>
          {menu === "sort" && (
            <div className={styles.popup + " right"}>
              {["Recently edited", "Title"].map((label) => (
                <button
                  key={label}
                  aria-current={label === order}
                  onClick={() => {
                    if (browsing) sortTrash(label);
                    else {
                      setSort(label);
                      pagination?.onSort?.(label === "Title");
                    }
                    setMenu(undefined);
                  }}
                >
                  {t(
                    label === "Title"
                      ? "library.title"
                      : browsing
                        ? "trash.recent"
                        : "library.recent",
                  )}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <label className={styles.search}>
        <Search />
        <input
          placeholder={t(browsing ? "trash.search" : "library.search")}
          aria-label={t(browsing ? "trash.search" : "library.search")}
          value={filter}
          ref={input}
          onChange={(e) => search(e.target.value)}
        />
        {filter ? (
          <IconButton label={t("library.clear")} onClick={() => search("")}>
            <X />
          </IconButton>
        ) : (
          <kbd>{navigator.platform.includes("Mac") ? "⌘ K" : "Ctrl K"}</kbd>
        )}
      </label>
      {tree && !browsing && "folder" in scope && (term || tree.scoped) && (
        <label
          className={styles.searchScope}
          title={tree.path(scope.folder).join(" › ")}
        >
          <input
            type="checkbox"
            checked={tree.scoped}
            onChange={(e) => tree.onScoped(e.target.checked)}
          />
          <span>
            {t("tree.scope", { folder: tree.path(scope.folder).at(-1) ?? "" })}
          </span>
        </label>
      )}
    </div>
  );
  return (
    <div
      className={`${styles.library} ${collapsed ? "collapsed" : ""} ${focus ? "focus" : ""}`}
      data-pane={pane}
    >
      <nav aria-label={t("library.name")} className={styles.rail}>
        <div className={"row " + styles.railBrand}>
          <Brand />
          <IconButton
            label={t("library.hide")}
            onClick={() => {
              collapse(true);
              setPane("list");
            }}
          >
            <PanelLeft />
          </IconButton>
        </div>
        <div className={styles.pop}>
          <button
            className={"primary " + styles.create}
            disabled={!actions}
            aria-expanded={menu === "new"}
            onClick={() => toggle("new")}
          >
            <Plus />
            {t("library.new")}
            <ChevronDown />
          </button>
          {actions && menu === "new" && (
            <div className={styles.popup}>
              {(Object.keys(formats) as Array<keyof typeof formats>).map(
                (k) => {
                  const Glyph = glyphs[k];
                  return (
                    <button
                      key={k}
                      onClick={() => {
                        setMenu(undefined);
                        if (k === "folder") leavePanel(() => open(k));
                        else if (panel?.active)
                          panel.createDocument(k, () => setPane("page"));
                        else open(k);
                      }}
                    >
                      <Glyph />
                      {t(`library.new.${k}`)}
                    </button>
                  );
                },
              )}
            </div>
          )}
        </div>
        {workspaceControl}
        <div className={styles.navigation}>
          {Object.entries(collections).map(([label, Glyph]) => (
            <button
              key={label}
              aria-current={
                !panel?.active &&
                !browsing &&
                (term
                  ? !scopedSearch && label === "All documents"
                  : "collection" in scope && title === label)
              }
              onClick={() =>
                go({ collection: label as keyof typeof collections })
              }
            >
              <Glyph />
              {labels[label as keyof typeof labels]}
            </button>
          ))}
          {actions && (
            <button
              className={styles.trash}
              aria-current={!panel?.active && browsing}
              aria-haspopup={trashPreview ? undefined : "dialog"}
              onClick={() =>
                leavePanel(() => {
                  if (trashPreview) {
                    setPane("list");
                    expand(false);
                    collapse(false);
                    searchTrash("");
                  }
                  showTrash(true);
                })
              }
            >
              <Trash2 />
              {t("trash.title")}
              {count > 0 && <span>{count}</span>}
            </button>
          )}
          <div className={"row " + styles.folders}>
            {t("library.folders")}
            {actions && (
              <IconButton
                label={t("library.new.folder")}
                onClick={() => leavePanel(() => open("folder"))}
              >
                <Plus />
              </IconButton>
            )}
          </div>
          <div className={styles.folderList}>
            {tree &&
            !tree.roots.length &&
            panel?.secretNames.length ? null : tree ? (
              <FolderTree
                key={tree.generation}
                {...tree}
                selected={
                  !panel?.active &&
                  !browsing &&
                  (!term || scopedSearch) &&
                  "folder" in scope
                    ? scope.folder
                    : undefined
                }
                onSelect={(folder) => go({ folder })}
                wrapRow={
                  actions
                    ? (node, row) => (
                        <ItemMenu
                          folder={node.id}
                          folderName={node.name}
                          color={node.color}
                          actions={actions}
                          portal={portal}
                          onOpen={() => go({ folder: node.id })}
                          onCreate={(kind) =>
                            leavePanel(() => open(kind, node.id))
                          }
                          onSubfolder={() =>
                            leavePanel(() => open("folder", node.id))
                          }
                          onMoveFolder={() =>
                            setFolderDialog({ action: "move", folder: node.id })
                          }
                          onDialog={({ action }) => {
                            if (action !== "move")
                              setFolderDialog({ action, folder: node.id });
                          }}
                        >
                          {row}
                        </ItemMenu>
                      )
                    : undefined
                }
              />
            ) : (
              folders.map((name) => (
                <ItemMenu
                  key={name}
                  folder={name}
                  portal={portal}
                  color={colors.get(name) ?? "slate"}
                  actions={actions}
                  onDialog={setDialog}
                  onOpen={() => go({ folder: name })}
                  onCreate={(kind) => leavePanel(() => open(kind, name))}
                >
                  <button
                    aria-current={
                      !panel?.active &&
                      !browsing &&
                      "folder" in scope &&
                      name === title &&
                      !query
                    }
                    onClick={() => go({ folder: name })}
                  >
                    <FolderClosed
                      data-color={colors.get(name) ?? "slate"}
                      className={styles.folder}
                    />
                    <span className="truncate">{name}</span>
                  </button>
                </ItemMenu>
              ))
            )}
          </div>
          {panel?.rows(() => {
            showTrash(false);
            expand(false);
            setPane("list");
          })}
        </div>
        <div className={styles.pop + " " + styles.account}>
          <button
            ref={accountButton}
            aria-expanded={menu === "account"}
            onClick={() => {
              if (menu !== "account") onAccountOpen?.();
              toggle("account");
            }}
          >
            <span className={styles.avatar}>
              {username[0].toUpperCase()}
              {inbox && inbox.count > 0 && (
                <span aria-hidden className={styles.dot} />
              )}
            </span>
            <span className="truncate">{username}</span>
            <ChevronsUpDown />
          </button>
          {menu === "account" && (
            <div className={styles.popup}>
              {release?.available ? (
                <a
                  className={styles.update}
                  href={release.available.changelog}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  <strong>
                    <CircleArrowUp aria-hidden />
                    {t("update.title")}
                  </strong>
                  <span className={styles.versions} aria-hidden="true">
                    v{release.current} <ArrowRight /> v
                    {release.available.version}
                  </span>
                  <span className="sr">
                    {t("update.versions", {
                      current: release.current,
                      available: release.available.version,
                    })}
                  </span>
                  <span className={styles.changelog}>
                    {t("update.view")} <ArrowUpRight aria-hidden />
                  </span>
                  <span className="sr">{t("update.external")}</span>
                </a>
              ) : (
                release && (
                  <span className={styles.version}>
                    MimePad v{release.current}
                  </span>
                )
              )}
              <button
                onClick={() => {
                  setMenu(undefined);
                  onSettings();
                }}
              >
                <Settings />
                {t("account.settings")}
              </button>
              {inbox && (
                <button
                  aria-haspopup="dialog"
                  onClick={() => {
                    setMenu(undefined);
                    accountButton.current?.focus();
                    inbox.open();
                  }}
                >
                  <Mail />
                  {inbox.label}
                  {inbox.count > 0 && (
                    <span className={styles.count}>{inbox.count}</span>
                  )}
                </button>
              )}
              <button onClick={onSignOut}>
                <LogOut />
                {t("account.signOut")}
              </button>
            </div>
          )}
        </div>
      </nav>
      {panel?.dialog}
      {panel?.active ? (
        panel.render({
          showFolders,
          list: () => setPane("list"),
          page: () => setPane("page"),
        })
      ) : browsing && actions && trashPreview ? (
        <TrashBrowser
          header={header}
          entries={trash}
          term={term}
          byTitle={order === "Title"}
          preview={trashPreview}
          canPurge={canPurge}
          onPurge={actions.purge}
          onPage={() => setPane("page")}
          onList={() => setPane("list")}
          onRestore={(entry) => {
            actions.restore(entry);
            showTrash(false);
            setPane("page");
          }}
        />
      ) : (
        <>
          <section className={styles.index} aria-label={t("library.docs")}>
            {header}
            <div
              ref={results}
              className={styles.results}
              aria-busy={
                pagination?.state === "loading" ||
                status === "loading" ||
                status === "refreshing"
              }
            >
              {status === "loading" || status === "refreshing" ? (
                <Skeleton
                  label={t(
                    status === "loading"
                      ? "library.loading"
                      : "library.refresh",
                  )}
                  rows={5}
                />
              ) : status === "error" ? (
                <div className={styles.empty} role="alert">
                  {t("library.failed")}
                  <button onClick={onRetry}>
                    <RotateCw />
                    {t("library.retry")}
                  </button>
                </div>
              ) : (
                <>
                  {!visible.length && (
                    <div className={styles.empty} role="status">
                      {term ? <Search /> : <Files />}
                      {term ? (
                        <>
                          <strong>
                            {t("library.none", { query: query.trim() })}
                          </strong>
                          <span>{t("library.searchHint")}</span>
                        </>
                      ) : (
                        t("library.empty")
                      )}
                      {(term || actions) && (
                        <button
                          onClick={() => (term ? onSearch("") : open("note"))}
                        >
                          {term ? t("library.clear") : t("library.new.note")}
                        </button>
                      )}
                    </div>
                  )}
                  <div
                    style={
                      pagination
                        ? { height: rows.getTotalSize(), position: "relative" }
                        : { display: "contents" }
                    }
                  >
                    {(pagination
                      ? windowRows.map((r) => r.index)
                      : visible.map((_, i) => i)
                    ).map((i, n) => {
                      const d = visible[i];
                      return (
                        <div
                          key={keyOf(d)}
                          data-index={i}
                          onFocus={
                            pagination ? () => setFocusedIndex(i) : undefined
                          }
                          onBlur={
                            pagination
                              ? () => setFocusedIndex(undefined)
                              : undefined
                          }
                          ref={pagination ? rows.measureElement : undefined}
                          style={
                            pagination
                              ? {
                                  position: "absolute",
                                  top: 0,
                                  width: "100%",
                                  transform:
                                    "translateY(" + windowRows[n].start + "px)",
                                  display: "flow-root",
                                }
                              : undefined
                          }
                        >
                          {(i === 0 ||
                            (sort !== "Title" &&
                              d.group !== visible[i - 1].group)) && (
                            <div className={styles.group}>
                              {sort === "Title"
                                ? t("library.byTitle")
                                : d.group}
                            </div>
                          )}
                          <ItemMenu
                            doc={d}
                            portal={portal}
                            actions={actions}
                            onDialog={(request) => {
                              if (tree && request.action === "move")
                                setFolderDialog({
                                  action: "moveDocument",
                                  document: request.target,
                                });
                              else setDialog(request);
                            }}
                            onOpen={() => {
                              onSelect(d);
                              setPane("page");
                            }}
                            onStar={() => onStar(d)}
                            canMove={
                              !!tree || folders.some((f) => f !== d.folder)
                            }
                          >
                            <button
                              className={styles.entry}
                              draggable={d.kind === "note"}
                              onDragStart={(event) => {
                                if (d.kind === "note")
                                  event.dataTransfer.setData(
                                    "application/x-mimepad-note",
                                    String(d.id),
                                  );
                              }}
                              aria-current={
                                !term &&
                                !!selected &&
                                keyOf(d) === keyOf(selected)
                              }
                              onClick={() => {
                                onSelect(d);
                                setPane("page");
                              }}
                            >
                              <EntryContent
                                document={d}
                                term={term}
                                location={tree?.path(d.folder)}
                              />
                            </button>
                          </ItemMenu>
                        </div>
                      );
                    })}
                  </div>
                  {pagination && !!visible.length && (
                    <div className={styles.more} role="status">
                      <button
                        aria-disabled={
                          !!status ||
                          pagination.state === "loading" ||
                          pagination.state === "end"
                        }
                        onClick={(event) => {
                          if (
                            !status &&
                            (pagination.state === "more" ||
                              pagination.state === "error")
                          ) {
                            keyboardLoad.current =
                              event.detail === 0
                                ? {
                                    index: visible.length,
                                    button: event.currentTarget,
                                  }
                                : undefined;
                            pagination.next();
                          }
                        }}
                      >
                        {pagination.state === "error"
                          ? t("library.retry")
                          : pagination.state === "end"
                            ? t("library.end")
                            : pagination.state === "loading"
                              ? t("library.loading")
                              : t("library.more")}
                      </button>
                    </div>
                  )}
                </>
              )}
            </div>
          </section>
          <main className={styles.page}>
            <header className={styles.bar}>
              <IconButton
                className={"icon " + styles.back}
                label={t("library.back")}
                onClick={() => {
                  setPane("list");
                  expand(false);
                }}
              >
                <ArrowLeft />
              </IconButton>
              {selected && (
                <>
                  <div className={styles.crumb}>
                    {documentPath.length > 1 ? (
                      <>
                        <div className={styles.path}>
                          <DetailTip
                            label={t("tree.path")}
                            triggerContent="…"
                            detail={[...documentPath, selected.title].join(
                              " / ",
                            )}
                          />
                        </div>
                        <ChevronRight />
                      </>
                    ) : (
                      <FolderClosed />
                    )}
                    <button
                      className="truncate"
                      onClick={() => go({ folder: selected.folder })}
                    >
                      {documentPath.at(-1) ?? selected.folder}
                    </button>
                    <ChevronRight />
                    {selected.kind === "note" && actions ? (
                      <input
                        key={keyOf(selected) + ":" + selected.title}
                        className={styles.title}
                        aria-label={t("library.noteTitle")}
                        title={selected.title}
                        defaultValue={selected.title}
                        onFocus={(e) => e.currentTarget.select()}
                        onKeyDown={(e) => {
                          if (e.nativeEvent.isComposing) return;
                          if (e.key === "Escape")
                            e.currentTarget.value = selected.title;
                          if (e.key === "Enter" || e.key === "Escape")
                            e.currentTarget.blur();
                        }}
                        onBlur={(e) => {
                          const name =
                            e.currentTarget.value.trim() || selected.title;
                          e.currentTarget.value = name;
                          if (name !== selected.title)
                            actions.renameDocument(selected, name);
                        }}
                      />
                    ) : (
                      <span className="truncate">{selected.title}</span>
                    )}
                  </div>
                  <div className={styles.actions}>
                    {tools}
                    <IconButton
                      label={
                        selected.starred
                          ? t("library.remove")
                          : t("library.add")
                      }
                      aria-pressed={!!selected.starred}
                      onClick={() => onStar(selected)}
                    >
                      <Star className={selected.starred ? "gold" : ""} />
                    </IconButton>
                    <div ref={setSourceSlot} className={styles.sourceSlot} />
                    <IconButton
                      className={"icon " + styles.wide}
                      label={focus ? t("library.expand") : t("library.focus")}
                      onClick={() => {
                        setPane("page");
                        expand(!focus);
                      }}
                    >
                      {focus ? <Minimize2 /> : <Maximize2 />}
                    </IconButton>
                  </div>
                </>
              )}
            </header>
            <DocumentActionSlot.Provider value={sourceSlot}>
              {children ?? (
                <div className={styles.blank}>
                  <FileText />
                  <h2>
                    {status === "loading"
                      ? t("library.load")
                      : t("library.select")}
                  </h2>
                </div>
              )}
            </DocumentActionSlot.Provider>
          </main>
        </>
      )}
      <div className={styles.portal} ref={portal} />
      {trashOpen && !trashPreview && (
        <Trash
          entries={trash}
          canPurge={canPurge}
          actions={actions}
          onClose={() => showTrash(false)}
        />
      )}
      {tree && actions && folderDialog && (
        <FolderDialog
          tree={tree}
          request={folderDialog}
          secretNames={panel?.secretNames}
          createSecret={
            panel
              ? async (name, password, signal) => {
                  await panel.createSecret(name, password, signal);
                  if (!signal.aborted) {
                    showTrash(false);
                    expand(false);
                    setPane("list");
                  }
                }
              : undefined
          }
          onClose={() => setFolderDialog(undefined)}
          submit={async (change, signal) => {
            const failure = await tree.submit(change, signal);
            if (!failure && !signal.aborted) {
              showTrash(false);
              onSearch("");
              setPane(change.action === "delete" ? "nav" : "list");
            }
            return failure;
          }}
        />
      )}
      {actions && dialog && (
        <ItemDialog
          documentTrash={!!trashPreview}
          dialog={dialog}
          documents={documents}
          folders={folders}
          actions={actions}
          onClose={() => setDialog(undefined)}
        />
      )}
      {actions && create && (
        <Modal
          title={t(`library.new.${create}`)}
          onClose={() => setCreate(undefined)}
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if ((create !== "note" && !name.trim()) || invalid || duplicate)
                return;
              showTrash(false);
              onCreate(create, name.trim(), folder);
              collapse(false);
              setPane(create === "folder" ? "list" : "page");
              setCreate(undefined);
            }}
          >
            <label>
              {create === "folder"
                ? t("library.folderName")
                : t("library.title")}
              <input
                autoFocus
                required={create !== "note"}
                placeholder={
                  create === "note" ? t("library.autoTitle") : undefined
                }
                value={name}
                onChange={(e) => rename(e.target.value)}
              />
            </label>
            {invalid && <span role="alert">{t("library.invalid")}</span>}
            {duplicate && <span role="alert">{t("library.duplicate")}</span>}
            {create !== "folder" &&
              (tree?.roots.length ? (
                <div className={styles.chooseFolder}>
                  <div>{t("library.folder")}</div>
                  <div>
                    <FolderTree {...tree} selected={folder} onSelect={choose} />
                  </div>
                  {folder && <small>{tree.path(folder).join(" › ")}</small>}
                </div>
              ) : (
                <label>
                  {t("library.folder")}
                  <input
                    required
                    list="folders"
                    value={folder}
                    onChange={(e) => choose(e.target.value)}
                  />
                  <datalist id="folders">
                    {folders.map((f) => (
                      <option key={f}>{f}</option>
                    ))}
                  </datalist>
                </label>
              ))}
            <button
              className="primary"
              disabled={
                (create !== "note" && !name.trim()) ||
                invalid ||
                duplicate ||
                (create !== "folder" && !folder.trim())
              }
            >
              {t(`library.create.${create}`)}
            </button>
          </form>
        </Modal>
      )}
    </div>
  );
}
