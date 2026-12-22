import { PageTail, type PageState } from "./SecretAccess";
import { RowMenu } from "./ItemMenu";
import { useRef } from "react";
import { useState, type ReactNode } from "react";
import Markdown from "react-markdown";
import {
  ArrowLeft,
  FileText,
  PenTool,
  LockKeyhole,
  LockKeyholeOpen,
  Plus,
  Search,
  Trash2,
  X,
  ShieldCheck,
  FolderLock,
} from "lucide-react";
import { IconButton, Modal, SaveStatus, Skeleton } from "./Controls";
import { CompareVersions } from "./Note";
import { Trash } from "./Trash";
import { useText } from "./i18n";
import type { SaveState, TrashEntry } from "./types";
import lib from "./Library.module.css";
import s from "./SecretFolder.module.css";

export type Scan =
  | "unavailable"
  | "limited"
  | "scanning"
  | "changed"
  | "cancelled"
  | "offline"
  | "complete";
export type SecretSummary = {
  kind?: "drawing" | "note";
  id: number;
  title: string;
  excerpt?: string;
};
export type SecretDocument = SecretSummary & { body: string; uid?: string };
type Props = {
  timers?: { idle: number; hidden: number };
  paging?: PageState;
  onMore?: () => void;
  onTrash?: () => void;
  trashState?: "loading" | "error";
  deleting?: boolean;
  name: string;
  notes: SecretSummary[];
  selected?: SecretDocument;
  status?: "titles" | "body" | "error" | "files" | "fileError";
  board?: ReactNode;
  onDrawing: () => void;
  save: SaveState;
  unsafe?: boolean;
  latest?: string;
  search?: { state: Scan; done: number; total: number };
  query: string;
  onQuery: (q: string) => void;
  onCancel: () => void;
  onRestart: () => void;
  onLock: () => void;
  onSelect: (id: number) => void;
  onNew: () => void;
  onEdit: (note: SecretDocument) => void;
  onRetry: () => void;
  onKeep: () => void;
  onReload: () => void;
  trash: TrashEntry[];
  onDelete: (id: number) => void;
  onRestore: (entry: TrashEntry) => void;
  onPurge: (entry: TrashEntry) => void;
  showFolders: ReactNode;
  list: () => void;
  page: () => void;
  initialDialog?: "trash" | "delete" | "compare";
  initialPreview?: boolean;
};
export function SecretRows({
  folders,
  active,
  onDelete,
  onOpen,
}: {
  folders: { id: number; name: string; unlocked: boolean }[];
  active?: number;
  onDelete: (id: number) => void;
  onOpen: (id: number) => void;
}) {
  const portal = useRef<HTMLDivElement>(null);
  return (
    <>
      {folders.map(({ id, name, unlocked }) => (
        <RowMenu
          key={id}
          folder
          portal={portal}
          name={name}
          onOpen={() => onOpen(id)}
          onDelete={() => onDelete(id)}
          row={
            <button
              className={s.folderRow}
              aria-current={active === id}
              onClick={() => onOpen(id)}
            >
              {unlocked ? <LockKeyholeOpen /> : <LockKeyhole />}
              <span className="truncate">{name}</span>
            </button>
          }
        />
      ))}
      <div ref={portal} className={lib.portal} />
    </>
  );
}
export function SecretFolder({
  timers = { idle: 15, hidden: 15 },
  name,
  paging,
  onMore,
  onTrash,
  trashState,
  deleting,
  notes,
  selected: note,
  board,
  onDrawing,
  save,
  unsafe,
  latest,
  status,
  search,
  query,
  onQuery,
  onCancel,
  onRestart,
  onLock,
  onSelect,
  onNew,
  onEdit,
  onRetry,
  onKeep,
  onReload,
  trash,
  onDelete,
  onRestore,
  onPurge,
  showFolders,
  list,
  page,
  initialDialog,
  initialPreview,
}: Props) {
  const t = useText();
  const [dialog, setDialog] = useState(initialDialog);
  const identity = note?.uid ?? note?.id;
  const [previewFor, setPreviewFor] = useState(
    initialPreview ? identity : undefined,
  );
  const preview = identity !== undefined && previewFor === identity;
  const drawing = note?.kind === "drawing";
  const close = () => setDialog(undefined);
  const create = () => {
    setPreviewFor(undefined);
    onNew();
    page();
  };
  const lock = (
    <IconButton
      label={t("secret.lock")}
      onClick={() => {
        onLock();
        list();
      }}
    >
      <LockKeyhole />
    </IconButton>
  );
  const busy = search?.state === "scanning",
    empty = !notes.length && !search && !status;
  return (
    <>
      <section data-secret className={lib.index} aria-label={t("secret.new")}>
        <div className={s.listTop}>
          <div className={s.line}>
            {showFolders}
            <LockKeyholeOpen />
            <h2 className="truncate">{name}</h2>
            <IconButton label={t("secret.newNote")} onClick={create}>
              <Plus />
            </IconButton>
            <IconButton
              label={t("library.new.drawing")}
              onClick={() => {
                onDrawing();
                page();
              }}
            >
              <PenTool />
            </IconButton>
            {lock}
          </div>
          <div className={s.search}>
            <Search />
            <input
              autoComplete="off"
              spellCheck={false}
              aria-label={t("secret.search")}
              placeholder={t("secret.search")}
              value={query}
              onChange={(e) => onQuery(e.target.value)}
            />
            {query && (
              <IconButton label={t("secret.clear")} onClick={() => onQuery("")}>
                <X />
              </IconButton>
            )}
          </div>
          <div className={s.hint}>{t("secret.local")}</div>
          {search && (
            <div className={s.scan}>
              <div role="status">
                {search.state === "complete"
                  ? t("secret.complete")
                  : search.state === "scanning"
                    ? t("secret.partial")
                    : t(`secret.${search.state}`)}
              </div>
              {busy && (
                <progress
                  value={search.done}
                  max={search.total}
                  aria-label={t("secret.search")}
                />
              )}
              {search.state !== "complete" && search.state !== "limited" && (
                <>
                  <span>
                    {t("secret.progress", {
                      done: search.done,
                      total: search.total,
                    })}
                  </span>
                  <button onClick={busy ? onCancel : onRestart}>
                    {t(busy ? "secret.cancelSearch" : "secret.restart")}
                  </button>
                </>
              )}
            </div>
          )}
        </div>
        <div className={s.rows} aria-busy={busy || status === "titles"}>
          {status === "titles" ? (
            <Skeleton label={t("secret.loadingTitles")} rows={5} />
          ) : (
            notes.map((n) => (
              <button
                className={s.item}
                key={n.id}
                aria-current={note?.id === n.id}
                onClick={() => {
                  setPreviewFor(undefined);
                  onSelect(n.id);
                  page();
                }}
              >
                {n.kind === "drawing" ? (
                  <PenTool aria-label={t("library.drawing")} />
                ) : (
                  <FileText />
                )}
                <span>
                  <strong className="truncate">
                    {n.title ||
                      t(
                        n.kind === "drawing"
                          ? "secret.untitled"
                          : "library.untitled",
                      )}
                  </strong>
                  {n.excerpt && <small>{n.excerpt}</small>}
                </span>
              </button>
            ))
          )}
          {!search && paging && onMore && (
            <PageTail state={paging} next={onMore} />
          )}
          {search?.state === "complete" && !notes.length && (
            <p role="status">{t("secret.none")}</p>
          )}
          {empty && (
            <div className={s.empty}>
              <FolderLock />
              <h2>{t("secret.empty")}</h2>
              <button className="primary" onClick={create}>
                <Plus />
                {t("secret.newNote")}
              </button>
            </div>
          )}
        </div>
        <div className={s.footer}>
          {trashState === "error" && (
            <span role="alert">{t("space.failed")}</span>
          )}
          <button
            onClick={() => {
              onTrash?.();
              setDialog("trash");
            }}
          >
            <Trash2 />
            {t("secret.trash")}
          </button>
        </div>
      </section>
      <main
        data-secret
        inert={deleting}
        aria-busy={deleting}
        className={lib.page}
      >
        <div className={s.bar}>
          <IconButton
            label={t("library.back")}
            className={"icon " + lib.back}
            onClick={list}
          >
            <ArrowLeft />
          </IconButton>
          <span className={"truncate " + s.breadcrumb}>{name}</span>
          {note && !status && (
            <>
              <SaveStatus state={save} />
              {!drawing && (
                <button
                  className="outline"
                  aria-pressed={preview}
                  onClick={() => setPreviewFor(preview ? undefined : identity)}
                >
                  {t(preview ? "secret.edit" : "secret.preview")}
                </button>
              )}
              <IconButton
                label={t(drawing ? "menu.delete.drawing" : "menu.delete.note")}
                onClick={() => setDialog("delete")}
              >
                <Trash2 />
              </IconButton>
            </>
          )}
          <button
            className={s.lock}
            onClick={() => {
              onLock();
              list();
            }}
            aria-label={t("secret.lock")}
          >
            <LockKeyhole />
            <span>{t("secret.lock")}</span>
          </button>
        </div>
        {status === "body" || status === "titles" || status === "files" ? (
          <div className={s.paper}>
            <Skeleton
              label={t(status === "files" ? "secret.files" : "secret.loading")}
              rows={4}
            />
          </div>
        ) : status === "error" || status === "fileError" ? (
          <div className={s.empty}>
            <p role="alert">
              {t(
                status === "fileError"
                  ? "secret.fileError"
                  : "secret.unavailable",
              )}
            </p>
            <button className="outline" onClick={onRetry}>
              {t("shared.retry")}
            </button>
          </div>
        ) : note ? (
          <>
            {unsafe ? (
              <div className={s.warning} role="alert">
                {t("secret.unsafe")}
              </div>
            ) : save === "failed" || save === "conflict" ? (
              <div role="alert" className={s.warning}>
                {t(save === "failed" ? "note.failed" : "note.conflict")}
                <button
                  className="outline"
                  onClick={
                    save === "failed" ? onRetry : () => setDialog("compare")
                  }
                >
                  {t(save === "failed" ? "secret.retry" : "note.compare")}
                </button>
              </div>
            ) : null}
            {drawing ? (
              <>
                <input
                  className={s.drawingTitle}
                  aria-label={t("secret.drawing")}
                  value={note.title}
                  placeholder={t("secret.untitled")}
                  autoComplete="off"
                  spellCheck={false}
                  onChange={(e) => onEdit({ ...note, title: e.target.value })}
                />
                {board}
              </>
            ) : (
              <div className={s.paper}>
                {preview ? (
                  <article>
                    <h1>{note.title}</h1>
                    <Markdown
                      skipHtml
                      disallowedElements={["img", "a"]}
                      unwrapDisallowed
                    >
                      {note.body}
                    </Markdown>
                  </article>
                ) : (
                  <>
                    <input
                      className={s.title}
                      autoComplete="off"
                      spellCheck={false}
                      aria-label={t("library.noteTitle")}
                      value={note.title}
                      placeholder={t("library.untitled")}
                      onChange={(e) =>
                        onEdit({ ...note, title: e.target.value })
                      }
                    />
                    <textarea
                      className={s.body}
                      autoComplete="off"
                      spellCheck={false}
                      aria-label={t("note.source")}
                      placeholder={t("note.start")}
                      value={note.body}
                      onChange={(e) =>
                        onEdit({ ...note, body: e.target.value })
                      }
                    />
                  </>
                )}
              </div>
            )}
          </>
        ) : (
          <div className={s.empty}>
            <ShieldCheck />
            <h2>{t(empty ? "secret.new" : "secret.open")}</h2>
            <p>{t("secret.privacy")}</p>
          </div>
        )}
        <div className={s.footer}>
          <ShieldCheck />
          {t("secret.plain")} · {t("secret.timing", timers)}
        </div>
      </main>
      {dialog === "trash" && (
        <Trash
          entries={trash}
          state={trashState}
          onClose={close}
          actions={{
            restore: (e) => {
              onRestore(e);
              close();
              page();
            },
            purge: onPurge,
          }}
        />
      )}
      {dialog === "compare" && note && latest !== undefined && (
        <CompareVersions
          draft={note.title + "\n" + note.body}
          latest={latest}
          onClose={close}
          onKeep={() => {
            onKeep();
            close();
          }}
          onReload={() => {
            onReload();
            close();
          }}
        />
      )}
      {dialog === "delete" && note && (
        <Modal
          title={t(drawing ? "menu.delete.drawing" : "menu.delete.note")}
          onClose={close}
        >
          <p>{note.title}</p>
          <p>{t("trash.keep")}</p>
          <div className="modal-footer">
            <button data-initial-focus onClick={close}>
              {t("shared.cancel")}
            </button>
            <button
              className={s.remove}
              onClick={() => {
                onDelete(note.id);
                close();
                list();
              }}
            >
              {t("trash.move")}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}
