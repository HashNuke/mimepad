import lib from "./Library.module.css";
import { EntryContent } from "./EntryContent";
import {
  ArrowLeft,
  RotateCcw,
  LockKeyhole,
  FileText,
  FolderClosed,
  PenTool,
  Trash2,
} from "lucide-react";
import { useState, type ReactNode } from "react";
import { useIntl } from "react-intl";
import { IconButton, Modal } from "./Controls";
import { useText } from "./i18n";
import type { DocumentItem, LibraryActions, TrashEntry } from "./types";
import styles from "./Trash.module.css";
import menu from "./ItemMenu.module.css";

export function useContentsLabel() {
  const intl = useIntl();
  const t = useText();
  return (documents: DocumentItem[]) => {
    const notes = documents.filter((d) => d.kind === "note").length;
    const drawings = documents.length - notes;
    const parts = [];
    if (notes) parts.push(t("trash.notes", { count: notes }));
    if (drawings) parts.push(t("trash.drawings", { count: drawings }));
    return intl.formatList(parts) || t("trash.emptyFolder");
  };
}

function title(entry: TrashEntry) {
  return entry.kind === "folder" ? entry.folder : entry.documents[0].title;
}

export function Trash({
  entries,
  state,
  canPurge = true,
  actions,
  onClose,
}: {
  entries: TrashEntry[];
  state?: "loading" | "error";
  canPurge?: boolean;
  actions?: Pick<LibraryActions, "restore" | "purge">;
  onClose: () => void;
}) {
  const t = useText();
  const contents = useContentsLabel();
  const [pending, confirm] = useState<TrashEntry>();
  const cancel = () => confirm(undefined);
  if (pending && actions && canPurge)
    return (
      <Modal key="purge" title={t("trash.purge")} onClose={cancel}>
        <p className={menu.detail + " " + styles.warning}>
          {pending.kind === "folder" && pending.documents.length
            ? t("trash.warningFolder", {
                name: title(pending),
                contents: contents(pending.documents),
              })
            : t("trash.warning", { name: title(pending) })}
        </p>
        <div className="modal-footer">
          <button data-initial-focus onClick={cancel}>
            {t("shared.cancel")}
          </button>
          <button
            className={menu.remove}
            onClick={() => {
              actions.purge(pending);
              cancel();
            }}
          >
            {t("trash.purge")}
          </button>
        </div>
      </Modal>
    );
  return (
    <Modal title={t("trash.title")} onClose={onClose}>
      <p className={styles.retention}>{t("trash.retention")}</p>
      {state === "error" ? (
        <p role="alert">{t("space.failed")}</p>
      ) : state === "loading" ? (
        <p role="status">{t("library.loading")}</p>
      ) : entries.length === 0 ? (
        <div role="status" className={styles.empty}>
          <Trash2 />
          {t("trash.empty")}
        </div>
      ) : (
        <ul className={styles.list}>
          {entries.map((entry) => {
            const Icon =
              entry.kind === "folder"
                ? FolderClosed
                : entry.documents[0].kind === "note"
                  ? FileText
                  : PenTool;
            return (
              <li key={entry.id} aria-label={title(entry)}>
                <Icon
                  data-color={entry.kind === "folder" ? entry.color : undefined}
                />
                <div>
                  <strong>{title(entry)}</strong>
                  <small>
                    {entry.kind === "folder"
                      ? contents(entry.documents)
                      : entry.folder}{" "}
                    ·{" "}
                    <span
                      className={
                        entry.daysRemaining <= 3 ? styles.soon : undefined
                      }
                    >
                      {t("trash.remaining", { count: entry.daysRemaining })}
                    </span>
                  </small>
                </div>
                {actions && (
                  <>
                    <button onClick={() => actions.restore(entry)}>
                      {t("trash.restore")}
                    </button>
                    {canPurge && (
                      <IconButton
                        label={t("trash.purgeItem", { name: title(entry) })}
                        onClick={() => confirm(entry)}
                      >
                        <Trash2 />
                      </IconButton>
                    )}
                  </>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </Modal>
  );
}

export type TrashPreview = {
  count?: number;
  browse?: (query: string, title: boolean) => void;
  state?: "loading" | "error" | "more" | "end";
  next?: () => void;
  initialId?: string;
  initialOpen?: boolean;
  render: (doc: DocumentItem) => ReactNode;
  path?: (entry: TrashEntry) => string[];
  destination: (entry: TrashEntry) => string;
};

export function TrashBrowser({
  entries,
  preview,
  header,
  term,
  byTitle,
  canPurge,
  onPurge,
  onRestore,
  onPage,
  onList,
}: {
  entries: TrashEntry[];
  state?: "loading" | "error";
  preview: TrashPreview;
  header: ReactNode;
  term: string;
  byTitle: boolean;
  canPurge: boolean;
  onRestore: LibraryActions["restore"];
  onPurge: LibraryActions["purge"];
  onPage: () => void;
  onList: () => void;
}) {
  const t = useText();
  const [chosen, select] = useState<string | undefined>(preview.initialId);
  const [pending, confirm] = useState<string>();
  const visible = entries.filter(
    (e): e is TrashEntry & { kind: "document" } => {
      if (e.kind !== "document") return false;
      const d = e.documents[0];
      return (
        !!preview.browse ||
        !term ||
        d.title.toLowerCase().includes(term) ||
        (d.kind === "note" &&
          (d.searchText ?? d.snippet).toLowerCase().includes(term))
      );
    },
  );
  if (!preview.browse && byTitle)
    visible.sort((a, b) =>
      a.documents[0].title.localeCompare(b.documents[0].title),
    );
  const active = visible.find((e) => e.id === chosen) ?? visible[0];
  const doc = active?.documents[0];
  const destination = active && preview.destination(active);
  const remove = visible.find((e) => e.id === pending);
  const cancel = () => confirm(undefined);
  return (
    <>
      <section className={lib.index} aria-label={t("trash.title")}>
        {header}
        <div className={lib.results}>
          {!visible.length &&
          (preview.state === "loading" ||
            preview.state === "error") ? null : !visible.length ? (
            <div className={lib.empty} role="status">
              <Trash2 />
              {term ? t("library.none", { query: term }) : t("trash.empty")}
            </div>
          ) : (
            <>
              <div className={lib.group}>
                {byTitle ? t("library.byTitle") : t("trash.recent")}
              </div>
              {visible.map((entry) => (
                <button
                  type="button"
                  className={lib.entry}
                  key={entry.id}
                  aria-current={active.id === entry.id}
                  onClick={() => {
                    select(entry.id);
                    onPage();
                  }}
                >
                  <EntryContent
                    document={entry.documents[0]}
                    location={preview.path?.(entry)}
                    term={term}
                    remaining={t("trash.remaining", {
                      count: entry.daysRemaining,
                    })}
                  />
                </button>
              ))}
            </>
          )}
          <div role="status">
            {preview.state === "loading" ? (
              t("library.load")
            ) : preview.state === "more" || preview.state === "error" ? (
              <button onClick={preview.next}>
                {t(preview.state === "more" ? "library.more" : "shared.retry")}
              </button>
            ) : null}
          </div>
        </div>
        <div className={styles.keep}>{t("trash.keep")}</div>
      </section>
      <main className={lib.page}>
        {active && doc ? (
          <>
            <header className={lib.bar}>
              <IconButton
                className={"icon " + lib.back}
                label={t("library.back")}
                onClick={onList}
              >
                <ArrowLeft />
              </IconButton>
              <div className={lib.crumb}>
                <Trash2 />
                <span className="truncate">{doc.title}</span>
              </div>
              <div className={lib.actions}>
                <button
                  className="primary"
                  title={t("trash.destination", {
                    folder: destination,
                  })}
                  onClick={() => onRestore(active)}
                >
                  <RotateCcw />
                  {t("trash.restore")}
                </button>
                {canPurge && (
                  <IconButton
                    label={t("trash.purgeItem", { name: doc.title })}
                    onClick={() => confirm(active.id)}
                  >
                    <Trash2 />
                  </IconButton>
                )}
              </div>
            </header>
            <div className={styles.readonly}>
              <LockKeyhole />
              <span>
                {t("shared.readonly")} ·{" "}
                {destination !== active.folder
                  ? t("trash.destination", { folder: destination })
                  : t("trash.edit")}
              </span>
              <span>
                {t("trash.remaining", { count: active.daysRemaining })}
              </span>
            </div>
            {preview.render(doc)}
          </>
        ) : null}
      </main>
      {canPurge && remove && (
        <Modal title={t("trash.purge")} onClose={cancel}>
          <p className={menu.detail + " " + styles.warning}>
            {t("trash.warning", { name: remove.documents[0].title })}
          </p>
          <div className="modal-footer">
            <button data-initial-focus onClick={cancel}>
              {t("shared.cancel")}
            </button>
            <button
              className={menu.remove}
              onClick={() => {
                onPurge(remove);
                cancel();
                onList();
              }}
            >
              {t("trash.purge")}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}
