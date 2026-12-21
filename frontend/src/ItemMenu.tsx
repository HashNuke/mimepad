import { useContentsLabel } from "./Trash";
import { Menu } from "@base-ui/react/menu";
import {
  ArrowUpRight,
  Check,
  Copy,
  Ellipsis,
  FileText,
  FolderInput,
  FolderPlus,
  PenTool,
  Pencil,
  Star,
  StarOff,
  Trash2,
} from "lucide-react";
import { useRef, useState, type ReactNode, type RefObject } from "react";
import { Modal } from "./Controls";
import { useText } from "./i18n";
import {
  folderColors,
  type DocumentItem,
  type FolderColor,
  type LibraryActions,
  type Kind,
} from "./types";
import styles from "./ItemMenu.module.css";

type Target = DocumentItem | string;
export type ItemDialogState =
  | { target: Target; action: "rename" | "delete" }
  | { target: DocumentItem; action: "move" };
type Props = {
  children: ReactNode;
  portal: RefObject<HTMLDivElement | null>;
  onOpen: () => void;
  onDialog: (dialog: ItemDialogState) => void;
  actions?: LibraryActions;
} & (
  | { doc: DocumentItem; onStar: () => void; canMove: boolean }
  | {
      folder: string;
      folderName?: string;
      onSubfolder?: () => void;
      onMoveFolder?: () => void;
      color: FolderColor;
      onCreate: (kind: Kind) => void;
    }
);

export function ItemMenu(props: Props) {
  const t = useText();
  const { actions, onDialog, onOpen } = props;
  const target = "doc" in props ? props.doc : props.folder;
  const name =
    "doc" in props ? props.doc.title : (props.folderName ?? props.folder);
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const [anchor, setAnchor] = useState<{
    getBoundingClientRect: () => DOMRect;
  }>();
  function show(x?: number, y?: number) {
    setAnchor(
      x === undefined
        ? undefined
        : { getBoundingClientRect: () => new DOMRect(x, y, 0, 0) },
    );
    trigger.current?.focus({ preventScroll: true });
    setOpen(true);
  }
  return (
    <div
      className={styles.row}
      data-kind={typeof target === "string" ? "folder" : "document"}
      onContextMenu={(e) => {
        e.preventDefault();
        if (e.clientX || e.clientY) show(e.clientX, e.clientY);
        else show();
      }}
      onKeyDown={(e) => {
        if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) {
          e.preventDefault();
          show();
        }
      }}
    >
      {props.children}
      <Menu.Root
        open={open}
        onOpenChange={(next) => {
          setOpen(next);
          if (!next) setAnchor(undefined);
        }}
        modal={false}
      >
        <Menu.Trigger
          ref={trigger}
          className={"icon " + styles.more}
          aria-label={t("menu.more", { name })}
        >
          <Ellipsis />
        </Menu.Trigger>
        <Menu.Portal container={props.portal}>
          <Menu.Positioner
            anchor={anchor}
            positionMethod="fixed"
            align={anchor ? "start" : "end"}
            sideOffset={4}
            collisionPadding={8}
            className={styles.position}
          >
            <Menu.Popup className={styles.popup} aria-label={name}>
              <div className={styles.label} title={name}>
                {name}
              </div>
              <Menu.Item className={styles.item} onClick={onOpen}>
                <ArrowUpRight />
                {t("menu.open")}
              </Menu.Item>
              {"doc" in props ? (
                <Menu.Item className={styles.item} onClick={props.onStar}>
                  {props.doc.starred ? <StarOff /> : <Star />}
                  {t(props.doc.starred ? "library.remove" : "library.add")}
                </Menu.Item>
              ) : (
                actions && (
                  <>
                    <Menu.Item
                      className={styles.item}
                      onClick={() => props.onCreate("note")}
                    >
                      <FileText />
                      {t("library.new.note")}
                    </Menu.Item>
                    <Menu.Item
                      className={styles.item}
                      onClick={() => props.onCreate("drawing")}
                    >
                      <PenTool />
                      {t("library.new.drawing")}
                    </Menu.Item>
                    {props.onSubfolder && (
                      <Menu.Item
                        className={styles.item}
                        onClick={props.onSubfolder}
                      >
                        <FolderPlus />
                        {t("tree.new")}
                      </Menu.Item>
                    )}
                  </>
                )
              )}
              {actions && (
                <>
                  <Menu.Separator className={styles.rule} />
                  <Menu.Item
                    className={styles.item}
                    onClick={() => onDialog({ action: "rename", target })}
                  >
                    <Pencil />
                    {t("menu.rename")}
                  </Menu.Item>
                  {"doc" in props ? (
                    <>
                      <Menu.Item
                        className={styles.item}
                        disabled={!props.canMove}
                        onClick={() =>
                          onDialog({ action: "move", target: props.doc })
                        }
                      >
                        <FolderInput />
                        {t("menu.move")}
                      </Menu.Item>
                      <Menu.Item
                        className={styles.item}
                        onClick={() => actions.duplicateDocument(props.doc)}
                      >
                        <Copy />
                        {t("menu.duplicate")}
                      </Menu.Item>
                    </>
                  ) : (
                    <>
                      {props.onMoveFolder && (
                        <Menu.Item
                          className={styles.item}
                          onClick={props.onMoveFolder}
                        >
                          <FolderInput />
                          {t("menu.move")}
                        </Menu.Item>
                      )}
                      <div className={styles.label}>{t("menu.color")}</div>
                      <Menu.RadioGroup
                        className={styles.colors}
                        aria-label={t("menu.color")}
                        value={props.color}
                        onValueChange={(value) =>
                          actions.changeColor(
                            props.folder,
                            value as FolderColor,
                          )
                        }
                      >
                        {folderColors.map((color) => (
                          <Menu.RadioItem
                            key={color}
                            value={color}
                            closeOnClick
                            className={styles.swatch}
                            data-color={color}
                            aria-label={t(`menu.${color}`)}
                            title={t(`menu.${color}`)}
                          >
                            <Menu.RadioItemIndicator>
                              <Check />
                            </Menu.RadioItemIndicator>
                          </Menu.RadioItem>
                        ))}
                      </Menu.RadioGroup>
                    </>
                  )}
                  <Menu.Separator className={styles.rule} />
                  <Menu.Item
                    className={styles.item + " " + styles.danger}
                    onClick={() => onDialog({ action: "delete", target })}
                  >
                    <Trash2 />
                    {t("menu.delete")}
                  </Menu.Item>
                </>
              )}
            </Menu.Popup>
          </Menu.Positioner>
        </Menu.Portal>
      </Menu.Root>
    </div>
  );
}

export function ItemDialog({
  documentTrash,
  dialog,
  documents,
  folders,
  actions,
  onClose,
}: {
  documentTrash?: boolean;
  dialog: ItemDialogState;
  documents: DocumentItem[];
  folders: string[];
  actions: LibraryActions;
  onClose: () => void;
}) {
  const t = useText();
  const { target, action } = dialog;
  const folder = typeof target === "string";
  const contentsLabel = useContentsLabel();
  const contents = folder ? documents.filter((d) => d.folder === target) : [];
  const title = folder ? target : target.title;
  const [name, setName] = useState(title);
  const next = name.trim();
  const destinations =
    dialog.action === "move"
      ? folders.filter((f) => f !== dialog.target.folder)
      : [];
  const [destination, choose] = useState(destinations[0] ?? "");
  const invalid = folder && (next.startsWith(".") || next.includes("/"));
  const duplicate = folder && next !== title && folders.includes(next);
  const disabled =
    action === "rename"
      ? !next || next === title || invalid || duplicate
      : action === "move" && !destinations.includes(destination);
  return (
    <Modal
      title={
        action === "delete"
          ? t(`menu.delete.${folder ? "folder" : target.kind}`)
          : t(`menu.${action}`)
      }
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (disabled) return;
          if (dialog.action === "move")
            actions.moveDocument(dialog.target, destination);
          else if (action === "rename") {
            if (folder) actions.renameFolder(target, next);
            else actions.renameDocument(target, next);
          } else if (folder) actions.deleteFolder(target);
          else actions.deleteDocument(target);
          onClose();
        }}
      >
        {action === "rename" ? (
          <>
            <label>
              {t(folder ? "library.folderName" : "library.title")}
              <input
                autoFocus
                onFocus={(e) => e.target.select()}
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
            {invalid && <span role="alert">{t("library.invalid")}</span>}
            {duplicate && <span role="alert">{t("library.duplicate")}</span>}
          </>
        ) : action === "move" ? (
          <>
            <p className={styles.detail}>{title}</p>
            <label>
              {t("library.folder")}
              <select
                className={styles.destination}
                autoFocus
                value={destination}
                onChange={(e) => choose(e.target.value)}
              >
                {destinations.map((f) => (
                  <option key={f}>{f}</option>
                ))}
              </select>
            </label>
          </>
        ) : (
          <p className={styles.detail}>
            {contents.length
              ? t(documentTrash ? "trash.documents" : "trash.folder", {
                  name: title,
                  contents: contentsLabel(contents),
                })
              : t(
                  folder && documentTrash
                    ? "trash.emptyDelete"
                    : "menu.confirm",
                  { name: title },
                )}
          </p>
        )}
        <div className="modal-footer">
          <button
            type="button"
            data-initial-focus={action === "delete" ? "" : undefined}
            onClick={onClose}
          >
            {t("shared.cancel")}
          </button>
          <button className="primary" disabled={disabled}>
            {t(
              action === "move"
                ? "menu.moveConfirm"
                : action === "rename"
                  ? "menu.rename"
                  : documentTrash && folder && !contents.length
                    ? "menu.delete.folder"
                    : "trash.move",
            )}
          </button>
        </div>
      </form>
    </Modal>
  );
}
