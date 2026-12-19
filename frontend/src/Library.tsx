import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  PanelLeft,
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
  ChevronRight,
  Maximize2,
  Minimize2,
  ArrowLeft,
  X,
  Menu,
  RotateCw,
  LoaderCircle,
} from "lucide-react";
import { Brand, IconButton, Modal } from "./Controls";
import { keyOf, type Kind, type LibraryProps } from "./types";

const collections = {
  "All documents": Files,
  Notes: FileText,
  Drawings: PenTool,
  Favorites: Star,
};
const formats = { note: "note", drawing: "drawing", folder: "folder" };
const glyphs = { note: FileText, drawing: PenTool, folder: FolderPlus };
export function Library({
  folders,
  documents,
  selected,
  query,
  onSearch,
  scope,
  onScope,
  onCreate,
  onSelect,
  onRetry,
  onStar,
  onSignOut,
  username,
  status,
  children,
  tools,
  startPane = "page",
}: LibraryProps & {
  children: ReactNode;
  tools?: ReactNode;
  startPane?: "page" | "list" | "nav";
}) {
  const [pane, setPane] = useState(startPane);
  const [collapsed, collapse] = useState(false);
  const [focus, expand] = useState(false);
  const [menu, setMenu] = useState<"new" | "account" | "sort">();
  const [sort, setSort] = useState("Recently edited");
  const [create, setCreate] = useState<Kind | "folder">();
  const [name, rename] = useState("");
  const [folder, choose] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const title = "folder" in scope ? scope.folder : scope.collection;
  function open(kind: NonNullable<typeof create>) {
    setMenu(undefined);
    rename("");
    choose("folder" in scope ? scope.folder : (folders[0] ?? ""));
    setCreate(kind);
  }
  useEffect(() => {
    const close = (e: Event) => {
      if (!(e.target as Element).closest(".pop")) setMenu(undefined);
    };
    const key = (e: KeyboardEvent) => {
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
  const visible = documents.filter((d) =>
    query.trim()
      ? [d.title, d.snippet, d.folder]
          .join(" ")
          .toLowerCase()
          .includes(query.trim().toLowerCase())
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
      className={`library ${collapsed ? "collapsed" : ""} ${focus ? "focus" : ""}`}
      data-pane={pane}
    >
      <nav aria-label="Library" className="rail">
        <div className="row rail-brand">
          <Brand />
          <IconButton
            label="Hide folders"
            onClick={() => {
              collapse(true);
              setPane("list");
            }}
          >
            <PanelLeft />
          </IconButton>
        </div>
        <div className="pop">
          <button
            className="primary create"
            aria-expanded={menu === "new"}
            onClick={() => toggle("new")}
          >
            <Plus />
            New
            <ChevronDown />
          </button>
          {menu === "new" && (
            <div className="popup">
              {(Object.keys(formats) as Array<keyof typeof formats>).map(
                (k) => {
                  const Glyph = glyphs[k];
                  return (
                    <button key={k} onClick={() => open(k)}>
                      <Glyph />
                      New {k}
                    </button>
                  );
                },
              )}
            </div>
          )}
        </div>
        {Object.entries(collections).map(([label, Glyph]) => (
          <button
            key={label}
            aria-current={"collection" in scope && title === label && !query}
            onClick={() =>
              go({ collection: label as keyof typeof collections })
            }
          >
            <Glyph />
            {label}
          </button>
        ))}
        <div className="row folders">
          Folders
          <IconButton label="New folder" onClick={() => open("folder")}>
            <Plus />
          </IconButton>
        </div>
        <div className="folder-list">
          {folders.map((name, i) => (
            <button
              key={name}
              aria-current={"folder" in scope && name === title && !query}
              onClick={() => go({ folder: name })}
            >
              <FolderClosed className={"folder c" + (i % 5)} />
              <span className="truncate">{name}</span>
            </button>
          ))}
        </div>
        <div className="pop account">
          {menu === "account" && (
            <div className="popup">
              <button onClick={onSignOut}>
                <LogOut />
                Sign out
              </button>
            </div>
          )}
          <button
            aria-expanded={menu === "account"}
            onClick={() => toggle("account")}
          >
            <span className="avatar">{username[0].toUpperCase()}</span>
            <span className="truncate">{username}</span>
            <ChevronsUpDown />
          </button>
        </div>
      </nav>
      <section className="index" aria-label="Documents">
        <div className="index-head">
          <div className="row">
            <IconButton
              label="Show folders"
              className="icon rail-toggle"
              onClick={() => {
                collapse(false);
                setPane("nav");
              }}
            >
              <Menu />
            </IconButton>
            <h2 className="truncate">{query ? "Search results" : title}</h2>
            <div className="pop">
              <IconButton
                label="Sort documents"
                aria-expanded={menu === "sort"}
                onClick={() => toggle("sort")}
              >
                <ArrowDownWideNarrow />
              </IconButton>
              {menu === "sort" && (
                <div className="popup right">
                  {["Recently edited", "Title"].map((label) => (
                    <button
                      key={label}
                      aria-current={label === sort}
                      onClick={() => {
                        setSort(label);
                        setMenu(undefined);
                      }}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
          <label className="search">
            <Search />
            <input
              placeholder="Search documents"
              aria-label="Search documents"
              value={query}
              ref={input}
              onChange={(e) => onSearch(e.target.value)}
            />
            {query ? (
              <IconButton label="Clear search" onClick={() => onSearch("")}>
                <X />
              </IconButton>
            ) : (
              <kbd>{navigator.platform.includes("Mac") ? "⌘ K" : "Ctrl K"}</kbd>
            )}
          </label>
        </div>
        <div
          className="results"
          aria-busy={status === "loading" || status === "refreshing"}
        >
          {status === "loading" ? (
            <div role="status">
              <span className="sr">Loading documents</span>
              {Array.from({ length: 5 }, (_, i) => (
                <div className="skeleton" aria-hidden key={i} />
              ))}
            </div>
          ) : status === "error" ? (
            <div className="empty" role="alert">
              Couldn’t load your documents.
              <button onClick={onRetry}>
                <RotateCw />
                Try again
              </button>
            </div>
          ) : (
            <>
              {status === "refreshing" && (
                <span className="status" role="status">
                  <LoaderCircle />
                  Refreshing…
                </span>
              )}
              {!visible.length && (
                <div className="empty" role="status">
                  <Files />
                  {query ? "No matching documents" : "No documents here yet"}
                  <button onClick={() => (query ? onSearch("") : open("note"))}>
                    {query ? "Clear search" : "New note"}
                  </button>
                </div>
              )}
              {visible.map((d, i) => {
                const Glyph = glyphs[d.kind];
                return (
                  <div key={keyOf(d)}>
                    {(i === 0 ||
                      (sort !== "Title" &&
                        d.group !== visible[i - 1].group)) && (
                      <div className="group">
                        {sort === "Title" ? "By title" : d.group}
                      </div>
                    )}
                    <button
                      className="entry"
                      aria-current={!!selected && keyOf(d) === keyOf(selected)}
                      onClick={() => {
                        onSelect(d);
                        setPane("page");
                      }}
                    >
                      <strong>
                        <Glyph aria-label={d.kind} className={d.kind} />
                        <span className="truncate">{d.title}</span>
                        {d.starred && (
                          <Star aria-label="Favorite" className="gold" />
                        )}
                      </strong>
                      <span className="snippet">{d.snippet}</span>
                      <small>
                        {d.date}
                        <span>·</span>
                        <span className="truncate">{d.folder}</span>
                      </small>
                    </button>
                  </div>
                );
              })}
            </>
          )}
        </div>
      </section>
      <main className="page">
        <header className="bar">
          <IconButton
            className="icon back"
            label="Back to documents"
            onClick={() => {
              setPane("list");
              expand(false);
            }}
          >
            <ArrowLeft />
          </IconButton>
          <IconButton
            className="icon wide"
            label={focus ? "Show library" : "Focus document"}
            onClick={() => expand(!focus)}
          >
            {focus ? <Minimize2 /> : <Maximize2 />}
          </IconButton>
          {selected && (
            <>
              <div className="crumb">
                <FolderClosed />
                <button
                  className="truncate"
                  onClick={() => go({ folder: selected.folder })}
                >
                  {selected.folder}
                </button>
                <ChevronRight />
                <span className="truncate">{selected.title}</span>
              </div>
              <div className="actions">
                {tools}
                <IconButton
                  label={selected.starred ? "Remove favorite" : "Add favorite"}
                  aria-pressed={!!selected.starred}
                  onClick={() => onStar(selected)}
                >
                  <Star className={selected.starred ? "gold" : ""} />
                </IconButton>
              </div>
            </>
          )}
        </header>
        {children ?? (
          <div className="blank">
            <FileText />
            <h2>
              {status === "loading" ? "Loading notebook…" : "Select a document"}
            </h2>
          </div>
        )}
      </main>
      {create && (
        <Modal title={"New " + create} onClose={() => setCreate(undefined)}>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (!name.trim() || invalid || duplicate) return;
              onCreate(create, name.trim(), folder);
              collapse(false);
              setPane(create === "folder" ? "list" : "page");
              setCreate(undefined);
            }}
          >
            <label>
              {create === "folder" ? "Folder name" : "Title"}
              <input
                autoFocus
                required
                value={name}
                onChange={(e) => rename(e.target.value)}
              />
            </label>
            {invalid && (
              <span role="alert">
                Use a visible folder name without slashes.
              </span>
            )}
            {duplicate && <span role="alert">This folder already exists.</span>}
            {create !== "folder" && (
              <label>
                Folder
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
                !name.trim() ||
                invalid ||
                duplicate ||
                (create !== "folder" && !folder.trim())
              }
            >
              Create {create}
            </button>
          </form>
        </Modal>
      )}
    </div>
  );
}
