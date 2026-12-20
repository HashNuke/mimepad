import { Trash } from "./Trash";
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
function resultPreview(text: string, term: string, fallback: string) {
  const index = term ? text.toLowerCase().indexOf(term) : -1;
  if (index < 0) return fallback;
  const start = Math.max(0, index - 24);
  const end = index + term.length;
  return (
    <>
      {start > 0 ? "…" : ""}
      {text.slice(start, index)}
      <mark>{text.slice(index, end)}</mark>
      {text.slice(end, end + 100)}
    </>
  );
}
export function Library({
  folders,
  trash,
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
  workspaceControl,
  inbox,
  canPurge = true,
  startPane = "page",
}: LibraryProps & {
  children: ReactNode;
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
  const title = "folder" in scope ? scope.folder : scope.collection;
  function open(kind: NonNullable<typeof create>, destination?: string) {
    setMenu(undefined);
    rename("");
    choose(
      destination ?? ("folder" in scope ? scope.folder : (folders[0] ?? "")),
    );
    if (kind === "note" && (destination || "folder" in scope)) {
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
      if (input.current?.closest("[hidden]")) return;
      if (e.key === "Escape") setMenu(undefined);
      if (
        !document.querySelector("dialog[open]") &&
        (e.metaKey || e.ctrlKey) &&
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
  }, [create]);
  const [trashOpen, showTrash] = useState(false);
  const term = query.trim().toLowerCase();
  const visible = documents.filter((d) =>
    term
      ? d.title.toLowerCase().includes(term) ||
        (d.kind === "note" &&
          (d.searchText ?? d.snippet).toLowerCase().includes(term))
      : "folder" in scope
        ? d.folder === scope.folder
        : scope.collection === "All documents" ||
          (scope.collection === "Favorites"
            ? d.starred
            : scope.collection === (d.kind === "note" ? "Notes" : "Drawings")),
  );
  if (sort === "Title") visible.sort((a, b) => a.title.localeCompare(b.title));
  const go = (s: typeof scope) => {
    onScope(s);
    onSearch("");
    setPane("list");
    expand(false);
    collapse(false);
  };
  const invalidFolder = (s: string) => s.startsWith(".") || s.includes("/");
  const invalid = invalidFolder((create === "folder" ? name : folder).trim());
  const duplicate = create === "folder" && folders.includes(name.trim());
  const toggle = (m: typeof menu) => setMenu(menu === m ? undefined : m);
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
          {menu === "new" && (
            <div className={styles.popup}>
              {(Object.keys(formats) as Array<keyof typeof formats>).map(
                (k) => {
                  const Glyph = glyphs[k];
                  return (
                    <button key={k} onClick={() => open(k)}>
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
                term
                  ? label === "All documents"
                  : "collection" in scope && title === label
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
              aria-haspopup="dialog"
              onClick={() => showTrash(true)}
            >
              <Trash2 />
              {t("trash.title")}
              {trash.length > 0 && <span>{trash.length}</span>}
            </button>
          )}
          <div className={"row " + styles.folders}>
            {t("library.folders")}
            {actions && (
              <IconButton
                label={t("library.new.folder")}
                onClick={() => open("folder")}
              >
                <Plus />
              </IconButton>
            )}
          </div>
          <div className={styles.folderList}>
            {folders.map((name) => (
              <ItemMenu
                key={name}
                folder={name}
                portal={portal}
                color={colors.get(name) ?? "slate"}
                actions={actions}
                onDialog={setDialog}
                onOpen={() => go({ folder: name })}
                onCreate={(kind) => open(kind, name)}
              >
                <button
                  aria-current={"folder" in scope && name === title && !query}
                  onClick={() => go({ folder: name })}
                >
                  <FolderClosed
                    data-color={colors.get(name) ?? "slate"}
                    className={styles.folder}
                  />
                  <span className="truncate">{name}</span>
                </button>
              </ItemMenu>
            ))}
          </div>
        </div>
        <div className={styles.pop + " " + styles.account}>
          <button
            ref={accountButton}
            aria-expanded={menu === "account"}
            onClick={() => toggle("account")}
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
      <section className={styles.index} aria-label={t("library.docs")}>
        <div className={styles.indexHead}>
          <div className="row">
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
            <h2 className="truncate">
              {term
                ? t("library.results")
                : "folder" in scope
                  ? scope.folder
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
                      aria-current={label === sort}
                      onClick={() => {
                        setSort(label);
                        setMenu(undefined);
                      }}
                    >
                      {t(
                        label === "Title" ? "library.title" : "library.recent",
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
              placeholder={t("library.search")}
              aria-label={t("library.search")}
              value={query}
              ref={input}
              onChange={(e) => onSearch(e.target.value)}
            />
            {query ? (
              <IconButton
                label={t("library.clear")}
                onClick={() => onSearch("")}
              >
                <X />
              </IconButton>
            ) : (
              <kbd>{navigator.platform.includes("Mac") ? "⌘ K" : "Ctrl K"}</kbd>
            )}
          </label>
        </div>
        <div
          className={styles.results}
          aria-busy={status === "loading" || status === "refreshing"}
        >
          {status === "loading" ? (
            <Skeleton label={t("library.loading")} rows={5} />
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
              {status === "refreshing" && (
                <Skeleton label={t("library.refresh")} />
              )}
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
              {visible.map((d, i) => {
                const Glyph = glyphs[d.kind];
                return (
                  <div key={keyOf(d)}>
                    {(i === 0 ||
                      (sort !== "Title" &&
                        d.group !== visible[i - 1].group)) && (
                      <div className={styles.group}>
                        {sort === "Title" ? t("library.byTitle") : d.group}
                      </div>
                    )}
                    <ItemMenu
                      doc={d}
                      portal={portal}
                      actions={actions}
                      onDialog={setDialog}
                      onOpen={() => {
                        onSelect(d);
                        setPane("page");
                      }}
                      onStar={() => onStar(d)}
                      canMove={folders.some((f) => f !== d.folder)}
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
                          !term && !!selected && keyOf(d) === keyOf(selected)
                        }
                        onClick={() => {
                          onSelect(d);
                          setPane("page");
                        }}
                      >
                        <strong>
                          <Glyph
                            aria-label={t(`library.${d.kind}`)}
                            className={d.kind}
                          />
                          <span className="truncate">{d.title}</span>
                          {d.starred && (
                            <Star
                              aria-label={t("library.favorite")}
                              className="gold"
                            />
                          )}
                        </strong>
                        <span className={styles.snippet}>
                          {term && d.kind === "note"
                            ? resultPreview(
                                d.searchText ?? d.snippet,
                                term,
                                d.snippet,
                              )
                            : d.snippet}
                        </span>
                        <small>
                          {d.date}
                          <span>·</span>
                          <span className="truncate">{d.folder}</span>
                        </small>
                      </button>
                    </ItemMenu>
                  </div>
                );
              })}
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
                <FolderClosed />
                <button
                  className="truncate"
                  onClick={() => go({ folder: selected.folder })}
                >
                  {selected.folder}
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
                    selected.starred ? t("library.remove") : t("library.add")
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
                {status === "loading" ? t("library.load") : t("library.select")}
              </h2>
            </div>
          )}
        </DocumentActionSlot.Provider>
      </main>
      <div className={styles.portal} ref={portal} />
      {trashOpen && (
        <Trash
          entries={trash}
          canPurge={canPurge}
          actions={actions}
          onClose={() => showTrash(false)}
        />
      )}
      {actions && dialog && (
        <ItemDialog
          dialog={dialog}
          documents={documents}
          folders={folders}
          actions={actions}
          onClose={() => setDialog(undefined)}
        />
      )}
      {create && (
        <Modal
          title={t(`library.new.${create}`)}
          onClose={() => setCreate(undefined)}
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if ((create !== "note" && !name.trim()) || invalid || duplicate)
                return;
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
            {create !== "folder" && (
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
            )}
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
