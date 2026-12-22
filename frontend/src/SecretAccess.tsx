import { useState, type ReactNode } from "react";
import { LockKeyhole, ShieldAlert, FolderLock } from "lucide-react";
import { Modal } from "./Controls";
import { useText } from "./i18n";
import s from "./SecretFolder.module.css";

type Submit = "ready" | "pending" | "error";
export function CreateSecretFolder({
  state,
  onClose,
  onCreate,
}: {
  state: Submit;
  onClose: () => void;
  onCreate: (name: string, passphrase: string) => void;
}) {
  const t = useText(),
    busy = state === "pending";
  const [name, setName] = useState(""),
    [password, setPassword] = useState(""),
    [again, repeat] = useState(""),
    [checked, check] = useState(false);
  const mismatch = !!again && again !== password;
  const valid =
    !!name.trim() && !!password.trim() && password === again && checked;
  return (
    <Modal title={t("secret.create")} onClose={onClose}>
      <form
        autoComplete="off"
        aria-busy={busy}
        onSubmit={(e) => {
          e.preventDefault();
          if (valid && !busy) onCreate(name.trim(), password);
        }}
      >
        <label>
          {t("secret.name")}
          <input
            data-initial-focus
            spellCheck={false}
            required
            value={name}
            disabled={busy}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        <label>
          {t("secret.password")}
          <input
            type="password"
            autoComplete="new-password"
            required
            value={password}
            disabled={busy}
            onChange={(e) => setPassword(e.target.value)}
          />
          <span className={s.hint}>{t("secret.hint")}</span>
        </label>
        <label>
          {t("secret.confirm")}
          <input
            type="password"
            autoComplete="new-password"
            required
            aria-invalid={mismatch}
            value={again}
            disabled={busy}
            onChange={(e) => repeat(e.target.value)}
          />
        </label>
        {mismatch && <span role="alert">{t("secret.mismatch")}</span>}
        <label className={s.ack}>
          <input
            type="checkbox"
            checked={checked}
            disabled={busy}
            onChange={(e) => check(e.target.checked)}
          />
          {t("secret.ack")}
        </label>
        {state === "error" && (
          <span role="alert">{t("secret.createError")}</span>
        )}
        <div className="modal-footer">
          <button type="button" onClick={onClose}>
            {t("shared.cancel")}
          </button>
          <button className="primary" disabled={!valid || busy}>
            <FolderLock />
            {t(busy ? "secret.creating" : "secret.create")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export type LockState =
  | "locked"
  | "unlocking"
  | "wrong"
  | "relocked"
  | "draft"
  | "hidden"
  | "unavailable";
export function SecretAccess({
  name,
  state,
  showFolders,
  onUnlock,
  onRemove,
}: {
  name: string;
  state: LockState;
  showFolders: ReactNode;
  onUnlock: (password: string) => void;
  onRemove: () => void;
}) {
  const t = useText(),
    busy = state === "unlocking";
  const [password, change] = useState("");
  const concealed = state === "hidden" || state === "unavailable";
  return (
    <main className={s.gate}>
      <div className={s.toggle}>{showFolders}</div>
      <div className={s.center}>
        <div className={s.seal}>
          <LockKeyhole />
        </div>
        <h2>
          {state === "hidden"
            ? t("secret.hidden")
            : state === "unavailable"
              ? t("secret.noAccess")
              : name}
        </h2>
        {!concealed && (
          <>
            <p role="status">
              {t(
                state === "relocked"
                  ? "secret.relocked"
                  : state === "draft"
                    ? "secret.draft"
                    : "secret.prompt",
              )}
            </p>
            <form
              autoComplete="off"
              aria-busy={busy}
              onSubmit={(e) => {
                e.preventDefault();
                if (password && !busy) {
                  onUnlock(password);
                  change("");
                }
              }}
            >
              <label>
                {t("secret.password")}
                <input
                  type="password"
                  autoComplete="off"
                  value={password}
                  disabled={busy}
                  onChange={(e) => change(e.target.value)}
                  aria-invalid={state === "wrong"}
                />
              </label>
              {state === "wrong" && <div role="alert">{t("secret.wrong")}</div>}
              <button className="primary" disabled={busy || !password}>
                {t(busy ? "secret.unlocking" : "secret.unlock")}
              </button>
            </form>
            <p className={s.hint}>{t("secret.timing")}</p>
            <button className={s.secondary} onClick={onRemove} disabled={busy}>
              {t("secret.remove")}
            </button>
          </>
        )}
      </div>
    </main>
  );
}

export function RemoveSecretFolder({
  name,
  verified,
  state,
  onClose,
  onVerify,
  onDelete,
}: {
  name: string;
  verified: boolean;
  state: Submit;
  onClose: () => void;
  onVerify: (password: string) => void;
  onDelete: () => void;
}) {
  const t = useText(),
    busy = state === "pending";
  const [value, setValue] = useState("");
  const valid = verified ? value === name : !!value;
  return (
    <Modal
      title={t(verified ? "secret.remove" : "secret.verify")}
      onClose={onClose}
    >
      <form
        aria-busy={busy}
        autoComplete="off"
        onSubmit={(e) => {
          e.preventDefault();
          if (!valid || busy) return;
          if (verified) onDelete();
          else {
            onVerify(value);
            setValue("");
          }
        }}
      >
        <div className={verified ? s.warning : undefined}>
          {verified && <ShieldAlert />}
          {verified
            ? t("secret.danger")
            : t("secret.verifyHint", { folder: name })}
        </div>
        <label>
          {verified ? t("secret.type", { folder: name }) : t("secret.account")}
          <input
            data-initial-focus
            type={verified ? "text" : "password"}
            autoComplete="off"
            value={value}
            disabled={busy}
            onChange={(e) => setValue(e.target.value)}
          />
        </label>
        {state === "error" && (
          <div role="alert">
            {t(verified ? "secret.removeError" : "secret.verifyError")}
          </div>
        )}
        <div className="modal-footer">
          <button type="button" onClick={onClose}>
            {t("shared.cancel")}
          </button>
          <button
            className={verified ? s.remove : "primary"}
            disabled={!valid || busy}
          >
            {t(
              verified
                ? busy
                  ? "secret.deleting"
                  : "trash.purge"
                : busy
                  ? "secret.verifyBusy"
                  : "secret.resume",
            )}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function SecretLeaveDialog({
  onClose,
  onDiscard,
  onRetry,
  conflict,
}: {
  onClose: () => void;
  onDiscard: () => void;
  onRetry: () => void;
  conflict: boolean;
}) {
  const t = useText();
  return (
    <Modal title={t("secret.unsaved")} onClose={onClose}>
      <p>{t(conflict ? "note.conflict" : "secret.leave")}</p>
      <div className="modal-footer">
        <button onClick={onDiscard}>{t("secret.discard")}</button>
        <button className="primary" onClick={onRetry}>
          {t(conflict ? "note.compare" : "secret.retry")}
        </button>
      </div>
    </Modal>
  );
}
