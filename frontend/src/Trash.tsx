import { FileText, FolderClosed, PenTool, Trash2 } from "lucide-react";
import { useState } from "react";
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
  canPurge = true,
  actions,
  onClose,
}: {
  entries: TrashEntry[];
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
      {entries.length === 0 ? (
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
