import { useEffect, useRef, useState } from "react";
import { Folders } from "lucide-react";
import { Modal } from "./Controls";
import { FolderTree, type FolderTreeProps } from "./FolderTree";
import { useText } from "./i18n";
import type { DocumentItem } from "./types";
import secretStyles from "./SecretFolder.module.css";
import s from "./FolderDialog.module.css";

export type FolderBrowser = Pick<
  FolderTreeProps,
  "branches" | "roots" | "onLoad" | "initialOpen"
> & {
  path: (id: string) => string[];
  parentOf: (id: string) => string | null;
};
export type FolderRequest =
  | { action: "create"; parent: string | null }
  | { action: "rename" | "delete" | "move"; folder: string }
  | { action: "moveDocument"; document: DocumentItem };
export type FolderChange = FolderRequest & {
  name: string;
  destination: string | null;
};
export type CreateSecret = (
  name: string,
  passphrase: string,
  signal: AbortSignal,
) => Promise<void>;
export type SubmitFolder = (
  change: FolderChange,
  signal: AbortSignal,
) => Promise<"duplicate" | "failed" | undefined>;

export function FolderDialog({
  tree,
  request,
  onClose,
  submit,
  createSecret,
  secretNames,
}: {
  tree: FolderBrowser;
  request: FolderRequest;
  onClose: () => void;
  submit: SubmitFolder;
  createSecret?: CreateSecret;
  secretNames?: string[];
}) {
  const t = useText();
  const { action } = request;
  const parent =
    request.action === "create"
      ? request.parent
      : request.action === "moveDocument"
        ? request.document.folder
        : tree.parentOf(request.folder);
  const source = "folder" in request ? request.folder : null;
  const original = source ? (tree.path(source).at(-1) ?? "") : "";
  const [name, setName] = useState(action === "rename" ? original : "");
  const [destination, setDestination] = useState(parent);
  const allowSecret = action === "create" && parent === null && !!createSecret;
  const [protectedFolder, protect] = useState(false);
  const secret = allowSecret && protectedFolder;
  const [password, setPassword] = useState(""),
    [again, repeat] = useState(""),
    [checked, check] = useState(false);
  const mismatch = !!again && password !== again;
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<"failed" | "duplicate">();
  const saving = useRef<AbortController | null>(null);
  useEffect(() => () => saving.current?.abort(), []);
  function close() {
    saving.current?.abort();
    onClose();
  }
  const moving = action === "move" || action === "moveDocument";
  const naming = action === "create" || action === "rename";
  const next = name.trim();
  const siblings =
    destination === null ? tree.roots : tree.branches[destination];
  const duplicate =
    error === "duplicate" ||
    (secret
      ? secretNames?.includes(next)
      : action !== "delete" &&
        action !== "moveDocument" &&
        Array.isArray(siblings) &&
        siblings.some(
          (f) => f.id !== source && f.name === (moving ? original : next),
        ));
  const invalid = naming && (next.startsWith(".") || next.includes("/"));
  const disabled =
    pending ||
    (secret &&
      (!checked ||
        Array.from(password.trim()).length < 15 ||
        password !== again)) ||
    duplicate ||
    invalid ||
    (naming && (!next || next === original)) ||
    (moving && destination === parent);
  const title =
    action === "create"
      ? t(parent === null ? "library.new.folder" : "tree.new")
      : action === "delete"
        ? t("menu.delete.folder")
        : moving
          ? t("menu.move")
          : t("menu.rename");
  const path = (id: string | null) =>
    id === null ? t("tree.root") : tree.path(id).join(" › ");
  const current =
    request.action === "moveDocument"
      ? request.document.title
      : source
        ? path(source)
        : path(parent);
  return (
    <Modal title={title} onClose={close}>
      <form
        className={secret ? s.protected : undefined}
        autoComplete={secret ? "off" : undefined}
        aria-busy={pending}
        onSubmit={async (e) => {
          e.preventDefault();
          if (disabled || saving.current) return;
          const controller = new AbortController();
          saving.current = controller;
          setPending(true);
          setError(undefined);
          try {
            const failure =
              secret && createSecret
                ? await createSecret(next, password, controller.signal)
                : await submit(
                    { ...request, name: next, destination },
                    controller.signal,
                  );
            if (!controller.signal.aborted) {
              if (failure) setError(failure);
              else onClose();
            }
          } catch {
            if (!controller.signal.aborted) setError("failed");
          } finally {
            saving.current = null;
            if (!controller.signal.aborted) setPending(false);
          }
        }}
      >
        <div className={s.path}>
          <Folders aria-hidden />
          {current}
        </div>
        {naming && (
          <label>
            {t("library.folderName")}
            <input
              data-initial-focus=""
              required
              disabled={pending}
              value={name}
              onFocus={(e) => e.currentTarget.select()}
              onChange={(e) => {
                setName(e.target.value);
                setError(undefined);
              }}
            />
          </label>
        )}
        {allowSecret && (
          <label className={secretStyles.ack}>
            <input
              type="checkbox"
              checked={secret}
              disabled={pending}
              onChange={(event) => {
                protect(event.target.checked);
                setPassword("");
                repeat("");
                check(false);
                setError(undefined);
              }}
            />
            {t("secret.new")}
          </label>
        )}
        {secret && (
          <>
            <label>
              {t("secret.password")}
              <input
                type="password"
                autoComplete="new-password"
                required
                value={password}
                disabled={pending}
                onChange={(e) => setPassword(e.target.value)}
              />
              <span className={secretStyles.hint}>{t("secret.hint")}</span>
            </label>
            <label>
              {t("secret.confirm")}
              <input
                type="password"
                autoComplete="new-password"
                required
                aria-invalid={mismatch}
                value={again}
                disabled={pending}
                onChange={(e) => repeat(e.target.value)}
              />
            </label>
            {mismatch && <span role="alert">{t("secret.mismatch")}</span>}
            <div className={secretStyles.hint}>{t("secret.titles")}</div>
            <label className={secretStyles.ack}>
              <input
                type="checkbox"
                checked={checked}
                disabled={pending}
                onChange={(e) => check(e.target.checked)}
              />
              {t("secret.ack")}
            </label>
          </>
        )}
        {moving && (
          <fieldset disabled={pending} className={s.locations}>
            <legend>{t("tree.destination")}</legend>
            <div className={s.scroll}>
              {action === "move" && (
                <button
                  type="button"
                  className={s.root}
                  aria-current={destination === null}
                  onClick={() => {
                    setDestination(null);
                    setError(undefined);
                  }}
                >
                  <Folders />
                  {t("tree.root")}
                </button>
              )}
              <FolderTree
                {...tree}
                exclude={source ?? undefined}
                selected={destination ?? undefined}
                onSelect={(id) => {
                  setDestination(id);
                  setError(undefined);
                }}
              />
            </div>
            <div className={s.chosen}>{path(destination)}</div>
          </fieldset>
        )}
        {action === "delete" && (
          <div className={s.warning}>{t("tree.delete")}</div>
        )}
        {(invalid || duplicate || error) && (
          <div role="alert">
            {t(
              invalid
                ? "library.invalid"
                : duplicate
                  ? "library.duplicate"
                  : secret
                    ? "secret.createError"
                    : "tree.saveFailed",
            )}
          </div>
        )}
        <div className="modal-footer">
          <button
            type="button"
            data-initial-focus={action === "delete" ? "" : undefined}
            onClick={close}
          >
            {t("shared.cancel")}
          </button>
          <button
            className={action === "delete" ? s.danger : "primary"}
            disabled={disabled}
          >
            {pending ? (
              <span role="status">{t("shared.saving")}</span>
            ) : (
              t(
                action === "delete"
                  ? "menu.delete.folder"
                  : action === "create"
                    ? secret
                      ? "secret.create"
                      : "library.create.folder"
                    : moving
                      ? "menu.moveConfirm"
                      : "menu.rename",
              )
            )}
          </button>
        </div>
      </form>
    </Modal>
  );
}
