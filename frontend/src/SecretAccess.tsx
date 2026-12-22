import { useState, useRef, useEffect, type ReactNode } from "react";
import {
  FileText,
  PenTool,
  LockKeyhole,
  ShieldAlert,
  FolderLock,
} from "lucide-react";
import { Modal, Skeleton } from "./Controls";
import { useText } from "./i18n";
import lib from "./Library.module.css";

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
    !!name.trim() &&
    Array.from(password.trim()).length >= 15 &&
    password === again &&
    checked;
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
        <div className={s.hint}>{t("secret.titles")}</div>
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
  timers = { idle: 15, hidden: 15 },
  name,
  state,
  showFolders,
  documents,
  selected,
  onSelect,
  onCancel,
  onMore,
  paging,
  onUnlock,
}: {
  name: string;
  timers?: { idle: number; hidden: number };
  state: LockState;
  showFolders: ReactNode;
  documents: { id: number; title: string; kind?: "drawing" | "note" }[];
  selected?: string;
  onSelect: (id?: number) => void;
  onCancel: () => void;
  onMore: () => void;
  paging: "more" | "loading" | "error" | "end";
  onUnlock: (password: string) => void;
}) {
  const t = useText(),
    busy = state === "unlocking";
  const [password, change] = useState("");
  const concealed = state === "hidden" || state === "unavailable";
  if (concealed)
    return (
      <main className={s.gate}>
        <div className={s.toggle}>{showFolders}</div>
        <div className={s.center}>
          <div className={s.seal}>
            <LockKeyhole />
          </div>
          <h2>{t(state === "hidden" ? "secret.hidden" : "secret.noAccess")}</h2>
        </div>
      </main>
    );
  return (
    <>
      <section className={lib.index} aria-label={name}>
        <div className={s.listTop}>
          <div className={s.line}>
            {showFolders}
            <LockKeyhole />
            <h2 className="truncate">{name}</h2>
          </div>
          <div className={s.hint}>{t("secret.pick")}</div>
          {(state === "draft" || state === "relocked") && (
            <p role="status" className={s.warning}>
              {t(state === "draft" ? "secret.draft" : "secret.relocked")}
            </p>
          )}
        </div>
        <div className={s.rows} aria-busy={paging === "loading"}>
          {documents.map((doc) => (
            <button
              key={doc.id}
              className={s.item}
              onClick={() => onSelect(doc.id)}
            >
              {doc.kind === "drawing" ? (
                <PenTool aria-label={t("library.drawing")} />
              ) : (
                <FileText aria-label={t("library.note")} />
              )}
              <span className="truncate">
                {doc.title ||
                  t(
                    doc.kind === "drawing"
                      ? "secret.untitled"
                      : "library.untitled",
                  )}
              </span>
            </button>
          ))}
          <PageTail state={paging} next={onMore} />
        </div>
        <div className={s.footer}>
          <button onClick={() => onSelect()}>{t("secret.unlock")}</button>
        </div>
      </section>
      <main className={lib.page}>
        <div className={s.center}>
          <div className={s.seal}>
            <LockKeyhole />
          </div>
          <h2>{name}</h2>
          <small className={s.hint}>{t("secret.titles")}</small>
        </div>
      </main>
      {selected !== undefined && (
        <Modal
          title={t("secret.unlock")}
          onClose={() => {
            change("");
            onCancel();
          }}
        >
          <p className={s.target}>
            {name}
            {selected === name ? "" : " › " + selected}
          </p>
          <p>{t("secret.prompt")}</p>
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
                data-initial-focus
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
          <p className={s.hint}>{t("secret.timing", timers)}</p>
        </Modal>
      )}
    </>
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

export type PageState = "more" | "loading" | "error" | "end";
export function PageTail({
  state,
  next,
}: {
  state: PageState;
  next: () => void;
}) {
  const t = useText(),
    sentinel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = sentinel.current;
    if (!el || state !== "more") return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          observer.disconnect();
          next();
        }
      },
      { root: el.parentElement, rootMargin: "0px 0px 180px" },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [state, next]);
  if (state === "loading")
    return <Skeleton label={t("secret.loadingTitles")} rows={2} />;
  if (state === "error")
    return (
      <>
        <p role="alert">{t("secret.moreError")}</p>
        <button className={s.more} onClick={next}>
          {t("shared.retry")}
        </button>
      </>
    );
  return state === "more" ? (
    <div aria-hidden ref={sentinel} style={{ height: 1 }} />
  ) : null;
}
