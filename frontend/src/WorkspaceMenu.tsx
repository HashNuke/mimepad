import { caseFold } from "unicode-case-folding";
import { useEffect, useRef, useState } from "react";
import {
  Building2,
  Check,
  ChevronsUpDown,
  Mail,
  Plus,
  Search,
  Settings2,
  UserRound,
  LogOut,
  Users,
  Link2,
  Download,
} from "lucide-react";
import { Brand, Modal, Skeleton } from "./Controls";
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
export type Panel =
  "list" | "create" | "settings" | "members" | "inbox" | "leave";
export type Request =
  | {
      kind:
        | "switch"
        | "create"
        | "slug"
        | "accept"
        | "decline"
        | "remove"
        | "revoke";
      value: string;
    }
  | { kind: "role" | "invite"; value: string; role: Role }
  | { kind: "leave" };
export type Failure =
  "failed" | "failInvite" | "taken" | "saveFirst" | "failSwitch";
export type MenuProps = {
  current: Space;
  spaces: Space[];
  invitations: Invitation[];
  origin: string;
  roster?: { members: Member[]; pending: Member[] };
  canEditAddress: boolean;
  canLeave: boolean;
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
function RoleSelect({
  role,
  label,
  change,
  disabled,
}: {
  role: Role;
  label: string;
  change: (role: Role) => void;
  disabled: boolean;
}) {
  const t = useText();
  return (
    <select
      aria-label={label}
      value={role}
      disabled={disabled}
      onChange={(e) => change(e.target.value as Role)}
    >
      {(["viewer", "editor", "admin"] as const).map((r) => (
        <option key={r} value={r}>
          {t(`space.${r}`)}
        </option>
      ))}
    </select>
  );
}
export function WorkspaceMenu({
  current,
  spaces,
  invitations,
  origin,
  roster,
  canEditAddress,
  canLeave,
  initialPanel,
  loading,
  onRequest,
}: MenuProps) {
  const t = useText();
  const [panel, setPanel] = useState<Panel | undefined>(initialPanel);
  const [query, filter] = useState("");
  const [name, rename] = useState("");
  const [slug, edit] = useState(current.slug);
  const [username, invite] = useState("");
  const [role, choose] = useState<Role>("viewer");
  const [remove, confirm] = useState<string>();
  const [error, fail] = useState<Failure | "invalid" | "badSlug">();
  const [notice, notify] = useState<"invited" | "saved">();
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
    notify(undefined);
    confirm(undefined);
    filter("");
    rename("");
    edit(current.slug);
    invite("");
    choose("viewer");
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
    notify(undefined);
    try {
      const result = await onRequest(action, controller.signal);
      if (controller.signal.aborted) return;
      if (result) {
        fail(result);
        return;
      }
      switch (action.kind) {
        case "switch":
        case "create":
        case "leave":
          show();
          break;
        case "role":
          if (
            roster?.members.some(
              (m) => m.self && m.username === action.value,
            ) &&
            action.role !== "admin"
          ) {
            show();
            break;
          }
          notify("saved");
          break;
        case "invite":
          invite("");
          notify("invited");
          break;
        case "remove":
          confirm(undefined);
          notify("saved");
          break;
        default:
          notify("saved");
      }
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
  ) : notice ? (
    <span role="status">
      {t(notice === "saved" ? "shared.saved" : "space.invited")}
    </span>
  ) : null;
  const back = () => show();
  const clean = slug.trim().toLowerCase();
  const activeTitle =
    panel === "leave"
      ? "leave"
      : panel === "inbox"
        ? "inbox"
        : panel === "create"
          ? "create"
          : "settings";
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
        {invitations.length > 0 && (
          <span className={s.dot}>{invitations.length}</span>
        )}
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
                    <span className={s.caption}>
                      <strong>{display(w)}</strong>
                      <small>
                        {t(`space.${w.role}`)} · /{w.slug}
                      </small>
                    </span>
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
              <button disabled={busy} onClick={() => show("settings")}>
                <Settings2 />
                {t("space.settings")}
              </button>
              <button disabled={busy} onClick={() => show("inbox")}>
                <Mail />
                {t("space.inbox")}
                {invitations.length > 0 && (
                  <span className={s.count}>{invitations.length}</span>
                )}
              </button>
            </div>
          </div>
        </dialog>
      )}
      {panel && panel !== "list" && (
        <Modal title={t(`space.${activeTitle}`)} onClose={back}>
          <div className={s.body} aria-busy={busy}>
            {panel === "create" && (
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
            )}
            {panel === "inbox" &&
              (!invitations.length ? (
                <p>{t("space.empty")}</p>
              ) : (
                invitations.map((i) => (
                  <div key={i.id} className={s.line}>
                    <span className={s.caption}>
                      <strong>{i.name}</strong>
                      <small>
                        {t("space.inviter", { name: i.from })} ·{" "}
                        {t(`space.${i.role}`)}
                      </small>
                    </span>
                    <button
                      disabled={busy}
                      onClick={() => send({ kind: "decline", value: i.id })}
                    >
                      {t("space.decline")}
                    </button>
                    <button
                      className="primary"
                      disabled={busy}
                      onClick={() => send({ kind: "accept", value: i.id })}
                    >
                      {t("space.accept")}
                    </button>
                  </div>
                ))
              ))}
            {panel === "leave" && (
              <>
                <p>{t("space.leaveDetail", { name: current.name })}</p>
                <div className={s.line}>
                  <button onClick={() => show("settings")}>
                    {t("shared.cancel")}
                  </button>
                  <button
                    className={s.danger}
                    disabled={busy}
                    onClick={() => send({ kind: "leave" })}
                  >
                    {t("space.leave")}
                  </button>
                </div>
              </>
            )}
            {(panel === "settings" || panel === "members") && (
              <>
                <div className={s.summary}>
                  <Badge space={current} />
                  <strong>{display(current)}</strong>
                  <small>{t(`space.${current.role}`)}</small>
                </div>
                {roster && (
                  <div className={s.tabs}>
                    <button
                      aria-pressed={panel === "settings"}
                      disabled={busy}
                      onClick={() => show("settings")}
                    >
                      <Link2 />
                      {t("space.address")}
                    </button>
                    <button
                      aria-pressed={panel === "members"}
                      disabled={busy}
                      onClick={() => show("members")}
                    >
                      <Users />
                      {t("space.members")}
                    </button>
                  </div>
                )}
                {panel === "settings" && (
                  <>
                    {current.personal && <p>{t("space.private")}</p>}
                    {canEditAddress ? (
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          if (
                            clean.length > 63 ||
                            !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(clean)
                          ) {
                            fail("badSlug");
                            return;
                          }
                          void send({ kind: "slug", value: clean });
                        }}
                      >
                        <label>
                          {t("space.address")}
                          <input
                            value={slug}
                            disabled={busy}
                            onChange={(e) => {
                              edit(e.target.value);
                              fail(undefined);
                              notify(undefined);
                            }}
                          />
                        </label>
                        <div>
                          <output>
                            {origin}/w/{clean}
                          </output>
                          <small>{t("space.help")}</small>
                        </div>
                        <button
                          className="primary"
                          disabled={busy || clean === current.slug}
                        >
                          {t("shared.save")}
                        </button>
                      </form>
                    ) : (
                      <>
                        <output>
                          {origin}/w/{current.slug}
                        </output>
                        <p>{t(`space.${current.role}Hint`)}</p>
                      </>
                    )}
                    {!current.personal &&
                      (canLeave ? (
                        <button
                          disabled={busy}
                          className={s.danger}
                          onClick={() => show("leave")}
                        >
                          <LogOut />
                          {t("space.leave")}
                        </button>
                      ) : (
                        <p>{t("space.last")}</p>
                      ))}
                  </>
                )}
                {panel === "members" &&
                  roster &&
                  (remove ? (
                    <>
                      <p>{t("space.removeDetail", { name: remove })}</p>
                      <div className={s.line}>
                        <button
                          disabled={busy}
                          onClick={() => confirm(undefined)}
                        >
                          {t("shared.cancel")}
                        </button>
                        <button
                          disabled={busy}
                          className={s.danger}
                          onClick={() =>
                            send({ kind: "remove", value: remove })
                          }
                        >
                          {t("space.remove")}
                        </button>
                      </div>
                    </>
                  ) : (
                    <>
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          if (username.trim())
                            void send({
                              kind: "invite",
                              value: username.trim(),
                              role,
                            });
                        }}
                      >
                        <label>
                          {t("space.invite")}
                          <input
                            placeholder={t("space.user")}
                            value={username}
                            disabled={busy}
                            onChange={(e) => {
                              invite(e.target.value);
                              fail(undefined);
                              notify(undefined);
                            }}
                          />
                        </label>
                        <div className={s.line}>
                          <RoleSelect
                            role={role}
                            label={t("space.role")}
                            change={choose}
                            disabled={busy}
                          />
                          <button
                            className="primary"
                            disabled={!username.trim() || busy}
                          >
                            {t("space.send")}
                          </button>
                        </div>
                        <small>{t(`space.${role}Hint`)}</small>
                      </form>
                      <h3>{t("space.members")}</h3>
                      {roster.members.map((m) => (
                        <div key={m.username} className={s.line}>
                          <strong>
                            {m.username}
                            {m.self && " · " + t("space.you")}
                          </strong>
                          <RoleSelect
                            role={m.role}
                            label={t("space.role") + " · " + m.username}
                            disabled={busy || !!m.protected}
                            change={(role) =>
                              send({ kind: "role", value: m.username, role })
                            }
                          />
                          {!m.self && (
                            <button
                              disabled={busy}
                              className={s.danger}
                              onClick={() => {
                                fail(undefined);
                                notify(undefined);
                                confirm(m.username);
                              }}
                            >
                              {t("space.remove")}
                            </button>
                          )}
                        </div>
                      ))}
                      {!canLeave && <small>{t("space.last")}</small>}
                      {roster.pending.length > 0 && (
                        <h3>{t("space.pending")}</h3>
                      )}
                      {roster.pending.map((m) => (
                        <div key={m.username} className={s.line}>
                          <strong>{m.username}</strong>
                          <small>{t(`space.${m.role}`)}</small>
                          <button
                            disabled={busy}
                            onClick={() =>
                              send({ kind: "revoke", value: m.username })
                            }
                          >
                            {t("space.revoke")}
                          </button>
                        </div>
                      ))}
                    </>
                  ))}
              </>
            )}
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
