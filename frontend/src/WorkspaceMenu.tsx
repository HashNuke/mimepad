import { caseFold } from "unicode-case-folding";
import { useEffect, useRef, useState } from "react";
import {
  Building2,
  Check,
  ChevronsUpDown,
  X,
  Plus,
  Search,
  Settings2,
  UserRound,
  Download,
} from "lucide-react";
import { Brand, IconButton, Modal, Skeleton } from "./Controls";
import { useText } from "./i18n";
import s from "./WorkspaceMenu.module.css";

export type Role = "admin" | "editor" | "viewer";
export type Space = {
  id: string;
  name: string;
  slug: string;
  role: Role;
  personal?: boolean;
};
export type Member = {
  username: string;
  role: Role;
  self?: boolean;
  protected?: boolean;
};
export type Invitation = { id: string; name: string; from: string; role: Role };
export type Panel = "list" | "create";
export type Request =
  | {
      kind: "switch" | "create" | "accept" | "decline" | "remove" | "revoke";
      value: string;
    }
  | { kind: "role" | "invite"; value: string; role: Role }
  | { kind: "link"; role: Role; onCreated: (id: string) => void }
  | { kind: "leave" }
  | { kind: "general"; name: string; slug: string };
export type Failure =
  "failed" | "failInvite" | "taken" | "saveFirst" | "failSwitch";
export type MenuProps = {
  current: Space;
  spaces: Space[];
  onSettings: () => void;
  initialPanel?: Panel;
  loading?: boolean;
  onRequest: (request: Request, signal: AbortSignal) => Promise<Failure | void>;
};
function Badge({ space }: { space: Space }) {
  return (
    <span className={s.badge}>
      {space.personal ? <UserRound /> : <Building2 />}
    </span>
  );
}
export function WorkspaceMenu({
  current,
  spaces,
  onSettings,
  initialPanel,
  loading,
  onRequest,
}: MenuProps) {
  const t = useText();
  const [panel, setPanel] = useState<Panel | undefined>(initialPanel);
  const [query, filter] = useState("");
  const [name, rename] = useState("");
  const [error, fail] = useState<Failure | "invalid">();
  const [busy, wait] = useState(false);
  const task = useRef<AbortController | null>(null);
  const popup = useRef<HTMLDialogElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const matches = spaces.filter((w) =>
    caseFold(w.name + " " + w.slug).includes(caseFold(query.trim())),
  );
  const display = (w: Space) => (w.personal ? t("space.personal") : w.name);
  function show(next?: Panel) {
    task.current?.abort();
    task.current = null;
    wait(false);
    fail(undefined);
    filter("");
    rename("");
    setPanel(next);
  }
  useEffect(() => () => task.current?.abort(), []);
  useEffect(() => {
    if (panel !== "list") return;
    const el = popup.current!;
    el.style.top =
      Math.min(
        button.current!.getBoundingClientRect().bottom + 4,
        window.innerHeight * 0.32,
      ) + "px";
    el.showModal();
    search.current?.focus();
    return () => el.close();
  }, [panel]);
  async function send(action: Request) {
    if (task.current) return;
    if (action.kind === "switch") search.current?.focus();
    const controller = new AbortController();
    task.current = controller;
    wait(true);
    fail(undefined);
    try {
      const result = await onRequest(action, controller.signal);
      if (controller.signal.aborted) return;
      if (result) {
        fail(result);
        return;
      }
      show();
    } catch {
      if (!controller.signal.aborted) fail("failed");
    } finally {
      if (task.current === controller) {
        task.current = null;
        wait(false);
      }
    }
  }
  const status = error ? (
    <p role="alert">{t(`space.${error}`)}</p>
  ) : busy ? (
    <span role="status">{t("space.busy")}</span>
  ) : null;
  const back = () => show();
  return (
    <div className={s.root}>
      <button
        ref={button}
        className={s.trigger}
        aria-haspopup="dialog"
        aria-expanded={panel === "list"}
        aria-label={t("space.switch", { name: display(current) })}
        onClick={() => show("list")}
      >
        <Badge space={current} />
        <span className="truncate">{display(current)}</span>
        <ChevronsUpDown />
      </button>
      {panel === "list" && (
        <dialog
          className={s.dropdown}
          ref={popup}
          aria-label={t("space.search")}
          onCancel={(e) => {
            e.preventDefault();
            back();
          }}
          onClick={(e) => {
            if (e.target === e.currentTarget) back();
          }}
        >
          <div
            aria-busy={busy || loading}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                back();
                return;
              }
              if (!["ArrowUp", "ArrowDown", "Enter"].includes(e.key)) return;
              const items = Array.from(
                e.currentTarget.querySelectorAll<HTMLButtonElement>(
                  "[data-option]:enabled",
                ),
              );
              const i = items.indexOf(e.target as HTMLButtonElement);
              if (e.target !== search.current && i < 0) return;
              if (e.key === "Enter") {
                if (e.target === search.current) items[0]?.click();
                return;
              }
              e.preventDefault();
              const next =
                e.key === "ArrowDown"
                  ? i + 1
                  : i === -1
                    ? items.length - 1
                    : i - 1;
              const target = items[next] ?? search.current;
              target?.focus();
            }}
          >
            <label className={s.search}>
              <Search />
              <input
                ref={search}
                type="search"
                aria-label={t("space.search")}
                placeholder={t("space.search")}
                value={query}
                onChange={(e) => filter(e.target.value)}
              />
            </label>
            <div className={s.results}>
              {loading ? (
                <Skeleton rows={2} label={t("space.loading")} />
              ) : matches.length === 0 ? (
                <p role="status">{t("space.none")}</p>
              ) : (
                matches.map((w) => (
                  <button
                    data-option
                    key={w.id}
                    disabled={busy}
                    aria-current={current.id === w.id}
                    onClick={() =>
                      current.id === w.id
                        ? back()
                        : send({ kind: "switch", value: w.id })
                    }
                  >
                    <Badge space={w} />
                    <strong className={s.caption}>{display(w)}</strong>
                    {w.id === current.id && <Check />}
                  </button>
                ))
              )}
            </div>
            {status}
            <div className={s.footer}>
              <button disabled={busy} onClick={() => show("create")}>
                <Plus />
                {t("space.create")}
              </button>
              <button
                disabled={busy}
                onClick={() => {
                  back();
                  onSettings();
                }}
              >
                <Settings2 />
                {t("space.settings")}
              </button>
            </div>
          </div>
        </dialog>
      )}
      {panel === "create" && (
        <Modal title={t("space.create")} onClose={back}>
          <div className={s.body} aria-busy={busy}>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const value = name.trim();
                if (
                  !value ||
                  caseFold(value) === "personal" ||
                  Array.from(value).length > 80
                ) {
                  fail("invalid");
                  return;
                }
                void send({ kind: "create", value });
              }}
            >
              <label>
                {t("space.name")}
                <input
                  data-initial-focus
                  value={name}
                  disabled={busy}
                  onChange={(e) => {
                    rename(e.target.value);
                    fail(undefined);
                  }}
                />
              </label>
              <small>{t("space.intro")}</small>
              <button className="primary" disabled={busy}>
                {t("space.create")}
              </button>
            </form>
            {status}
          </div>
        </Modal>
      )}
    </div>
  );
}
export function MissingPage({ onHome }: { onHome: () => void }) {
  const t = useText();
  return (
    <main className={s.missing}>
      <Brand />
      <strong>404</strong>
      <h1>{t("space.missing")}</h1>
      <button className="primary" onClick={onHome}>
        {t("space.home")}
      </button>
    </main>
  );
}
export function DraftRecovery({
  onDownload,
  onDiscard,
}: {
  onDownload: () => void;
  onDiscard: () => void;
}) {
  const t = useText();
  return (
    <section className={s.recovery} role="alert">
      <span>{t("space.demoted")}</span>
      <button className="outline" onClick={onDownload}>
        <Download />
        {t("space.download")}
      </button>
      <button onClick={onDiscard}>{t("space.discard")}</button>
    </section>
  );
}

export function InvitationInbox({
  invitations,
  onRequest,
  onClose,
}: {
  invitations: Invitation[];
  onRequest: MenuProps["onRequest"];
  onClose: () => void;
}) {
  const t = useText();
  const task = useRef<AbortController | null>(null);
  const [busy, wait] = useState(false);
  const [error, fail] = useState<Failure>();
  useEffect(() => () => task.current?.abort(), []);
  async function respond(kind: "accept" | "decline", value: string) {
    if (task.current) return;
    const controller = new AbortController();
    task.current = controller;
    wait(true);
    fail(undefined);
    try {
      const result = await onRequest({ kind, value }, controller.signal);
      if (result && !controller.signal.aborted) fail(result);
    } catch {
      if (!controller.signal.aborted) fail("failed");
    } finally {
      task.current = null;
      if (!controller.signal.aborted) wait(false);
    }
  }
  return (
    <Modal title={t("space.inbox")} onClose={onClose}>
      <div className={s.inbox} aria-busy={busy}>
        {!invitations.length && <p role="status">{t("space.empty")}</p>}
        {invitations.map((i) => (
          <div key={i.id} className={s.line} role="group" aria-label={i.name}>
            <span className={s.caption}>
              <strong>{i.name}</strong>
              <small>
                {t("space.inviter", { name: i.from })} · {t(`space.${i.role}`)}
              </small>
            </span>
            <InvitationActions
              busy={busy}
              respond={(action) => respond(action, i.id)}
            />
          </div>
        ))}
        {busy && <span role="status">{t("space.busy")}</span>}
        {error && <p role="alert">{t(`space.${error}`)}</p>}
      </div>
    </Modal>
  );
}

export function InvitationActions({
  busy,
  respond,
}: {
  busy: boolean;
  respond: (action: "accept" | "decline") => void;
}) {
  const t = useText();
  return (
    <div className={s.responses}>
      {" "}
      <IconButton
        label={t("space.decline")}
        disabled={busy}
        onClick={() => respond("decline")}
      >
        <X />
      </IconButton>
      <IconButton
        className="icon primary"
        label={t("space.accept")}
        disabled={busy}
        onClick={() => respond("accept")}
      >
        <Check />
      </IconButton>
    </div>
  );
}
