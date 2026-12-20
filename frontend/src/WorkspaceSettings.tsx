import { useIntl } from "react-intl";
import { useId, useEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  Building2,
  ChevronDown,
  Copy,
  Check,
  Link2,
  LockKeyhole,
  LogOut,
  Mail,
  Plus,
  Settings2,
  Users,
  UserRound,
} from "lucide-react";
import { caseFold } from "unicode-case-folding";
import { Brand, Modal } from "./Controls";
import { useText } from "./i18n";
import type {
  Failure,
  Member,
  MenuProps,
  Request,
  Role,
  Space,
} from "./WorkspaceMenu";
import s from "./WorkspaceSettings.module.css";

export type Section = "settings" | "members" | "leave";
export type PendingInvite = { id: string; role: Role } & (
  | { username: string; createdAt?: never }
  | { username?: never; createdAt: number }
);
type Props = {
  invitationURL: (invitation: PendingInvite) => string;
  onCopy: (url: string) => Promise<void>;
  current: Space;
  origin: string;
  initialSection: Section;
  initialInviteMethod?: "username" | "link";
  canLeave: boolean;
  canEdit: boolean;
  roster?: { members: Member[]; pending: PendingInvite[] };
  onBack: () => void;
  onSection?: (section: Section) => void;
  onCreate: () => void;
  onRequest: MenuProps["onRequest"];
};
function RoleSelect({
  value,
  label,
  disabled,
  onChange,
}: {
  value: Role;
  label: string;
  disabled: boolean;
  onChange: (role: Role) => void;
}) {
  const t = useText();
  return (
    <span className={s.select}>
      <select
        value={value}
        aria-label={label}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value as Role)}
      >
        {(["viewer", "editor", "admin"] as const).map((role) => (
          <option key={role} value={role}>
            {t(`space.${role}`)}
          </option>
        ))}
      </select>
      <ChevronDown aria-hidden />
    </span>
  );
}

export function WorkspaceSettings({
  current,
  origin,
  invitationURL,
  onCopy,
  initialSection,
  initialInviteMethod,
  roster,
  canEdit,
  canLeave,
  onBack,
  onSection,
  onCreate,
  onRequest,
}: Props) {
  const t = useText();
  const personal = current.personal;
  const title = personal ? t("space.personal") : current.name;
  const [members, select] = useState(initialSection === "members");
  const [confirm, ask] = useState<
    { kind: "leave" } | { kind: "remove"; value: string } | undefined
  >(initialSection === "leave" && canLeave ? { kind: "leave" } : undefined);
  const [name, rename] = useState(title);
  const [slug, edit] = useState(current.slug);
  const tabId = useId();
  const [linkId, showLink] = useState<string>();
  const created = roster?.pending.find((m) => m.id === linkId);
  const generate = useRef<HTMLButtonElement>(null);
  const [byLink, linkMode] = useState(initialInviteMethod === "link");
  const [username, invite] = useState("");
  const [role, choose] = useState<Role>("viewer");
  const [error, fail] = useState<Failure | "invalid" | "badSlug">();
  const [notice, notify] = useState<"space.invited" | "shared.saved">();
  const [busy, wait] = useState(false);
  const request = useRef<AbortController | null>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const showMembers = members && (personal || !!roster);
  const clean = slug.trim().toLowerCase();
  function clear() {
    fail(undefined);
    notify(undefined);
  }
  function cancel() {
    request.current?.abort();
    request.current = null;
    wait(false);
    ask(undefined);
    clear();
  }
  useEffect(() => () => request.current?.abort(), []);
  useEffect(() => {
    heading.current?.focus();
  }, [showMembers]);
  async function send(action: Request) {
    if (request.current) return;
    const task = new AbortController();
    request.current = task;
    wait(true);
    clear();
    try {
      const result = await onRequest(action, task.signal);
      if (task.signal.aborted) return;
      if (result) {
        fail(result);
        return;
      }
      if (
        action.kind === "role" &&
        action.role !== "admin" &&
        roster?.members.some((m) => m.username === action.value && m.self)
      ) {
        onBack();
        return;
      }
      if (action.kind === "general") {
        rename(action.name);
        edit(action.slug);
      }
      if (action.kind === "invite") invite("");
      ask(undefined);
      if (action.kind !== "link")
        notify(action.kind === "invite" ? "space.invited" : "shared.saved");
    } catch {
      if (!task.signal.aborted) fail("failed");
    } finally {
      if (request.current === task) {
        request.current = null;
        wait(false);
      }
    }
  }
  const status = error ? (
    <p role="alert">{t(`space.${error}`)}</p>
  ) : busy || notice ? (
    <span role="status">{t(busy ? "space.busy" : notice!)}</span>
  ) : null;
  return (
    <div className={s.layout}>
      <aside className={s.rail}>
        <Brand />
        <button className={s.back} onClick={onBack}>
          <ArrowLeft />
          {t("space.back")}
        </button>
        <div className={s.identity}>
          <span>{personal ? <UserRound /> : <Building2 />}</span>
          <div>
            <strong>{title}</strong>
            <small>{t(`space.${current.role}`)}</small>
          </div>
        </div>
        <nav aria-label={t("space.settings")}>
          <button
            aria-current={!showMembers ? "page" : undefined}
            disabled={busy}
            onClick={() => {
              select(false);
              onSection?.("settings");
              clear();
            }}
          >
            <Settings2 /> {t("space.general")}
          </button>
          {(personal || roster) && (
            <button
              aria-current={showMembers ? "page" : undefined}
              disabled={busy}
              onClick={() => {
                select(true);
                onSection?.("members");
                clear();
              }}
            >
              <Users /> {t("space.members")}
            </button>
          )}
        </nav>
      </aside>
      <main className={s.main} aria-busy={busy}>
        <header>
          <small>{t("space.settings")}</small>
          <h1 ref={heading} tabIndex={-1}>
            {t(showMembers ? "space.members" : "space.general")}
          </h1>
        </header>
        {!showMembers ? (
          <>
            <form
              className={s.general}
              onSubmit={(e) => {
                e.preventDefault();
                if (!canEdit) return;
                if (
                  !personal &&
                  (!name.trim() ||
                    caseFold(name.trim()) === "personal" ||
                    Array.from(name.trim()).length > 80)
                ) {
                  fail("invalid");
                  return;
                }
                if (
                  clean.length > 63 ||
                  !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(clean)
                ) {
                  fail("badSlug");
                  return;
                }
                void send({
                  kind: "general",
                  name: personal ? current.name : name.trim(),
                  slug: clean,
                });
              }}
            >
              <label>
                {t("space.name")}
                <input
                  value={name}
                  disabled={busy || !canEdit || personal}
                  onChange={(e) => {
                    rename(e.target.value);
                    clear();
                  }}
                />
              </label>
              <div>
                <label>
                  {t("space.address")}
                  <input
                    value={slug}
                    autoCapitalize="off"
                    spellCheck={false}
                    disabled={busy || !canEdit}
                    onChange={(e) => {
                      edit(e.target.value);
                      clear();
                    }}
                  />
                </label>
                <output>
                  {origin}/w/{clean}
                </output>
                {canEdit && <p>{t("space.help")}</p>}
              </div>
              {canEdit ? (
                <div className={s.actions}>
                  <button
                    className="primary"
                    disabled={
                      busy || (clean === current.slug && name.trim() === title)
                    }
                  >
                    {t("shared.save")}
                  </button>
                  {!confirm && status}
                </div>
              ) : (
                <p>{t(`space.${current.role}Hint`)}</p>
              )}
            </form>
            {!personal && (
              <div className={s.leave}>
                {canLeave ? (
                  <button
                    className="outline"
                    disabled={busy}
                    onClick={() => {
                      clear();
                      ask({ kind: "leave" });
                    }}
                  >
                    <LogOut />
                    {t("space.leave")}
                  </button>
                ) : (
                  <p>{t("space.last")}</p>
                )}
              </div>
            )}
          </>
        ) : personal ? (
          <section className={s.private}>
            <span>
              <LockKeyhole />
            </span>
            <p>{t("space.private")}</p>
            <button className="primary" onClick={onCreate}>
              <Plus />
              {t("space.create")}
            </button>
          </section>
        ) : (
          roster && (
            <>
              <div
                className={s.methods}
                role="tablist"
                aria-label={t("invite.method")}
              >
                {([false, true] as const).map((mode) => (
                  <button
                    type="button"
                    disabled={busy}
                    key={String(mode)}
                    role="tab"
                    id={tabId + mode}
                    aria-controls={tabId}
                    aria-selected={mode === byLink}
                    tabIndex={mode === byLink ? 0 : -1}
                    onKeyDown={(e) => {
                      if (
                        !["ArrowRight", "ArrowLeft", "Home", "End"].includes(
                          e.key,
                        )
                      )
                        return;
                      e.preventDefault();
                      const next =
                        e.key === "Home"
                          ? false
                          : e.key === "End"
                            ? true
                            : !mode;
                      const target = document.getElementById(tabId + next);
                      target?.click();
                      target?.focus();
                    }}
                    onClick={() => {
                      linkMode(mode);
                      clear();
                    }}
                  >
                    {mode ? <Link2 /> : <UserRound />}
                    {t(mode ? "invite.byLink" : "space.invite")}
                  </button>
                ))}
              </div>
              <form
                id={tabId}
                role="tabpanel"
                aria-labelledby={tabId + byLink}
                className={s.invite}
                onSubmit={(e) => {
                  e.preventDefault();
                  if (byLink)
                    void send({ kind: "link", role, onCreated: showLink });
                  else if (username.trim())
                    void send({ kind: "invite", value: username.trim(), role });
                }}
              >
                {byLink ? (
                  <p className={s.linkLabel}>{t("invite.info")}</p>
                ) : (
                  <input
                    aria-label={t("space.user")}
                    placeholder={t("space.user")}
                    value={username}
                    disabled={busy}
                    onChange={(e) => {
                      invite(e.target.value);
                      clear();
                    }}
                  />
                )}
                <RoleSelect
                  label={t("space.role")}
                  value={role}
                  disabled={busy}
                  onChange={choose}
                />
                <button
                  className="primary"
                  ref={generate}
                  disabled={busy || (!byLink && !username.trim())}
                >
                  {t(byLink ? "invite.generate" : "space.send")}
                </button>
                {!byLink && <p>{t("invite.named")}</p>}
              </form>
              {!confirm && status}
              <section>
                <h2>
                  {t("space.pending")} <span>{roster.pending.length}</span>
                </h2>
                {!roster.pending.length && <p>{t("space.empty")}</p>}
                {roster.pending.map((m) => (
                  <div key={m.id} className={s.row + " " + s.pending}>
                    <span className={s.avatar}>
                      {m.username ? <Mail /> : <Link2 />}
                    </span>
                    <strong>
                      {m.username ?? t("invite.link")}
                      {m.createdAt !== undefined && (
                        <CreatedAt value={m.createdAt} />
                      )}
                    </strong>
                    <span className={s.pill}>{t(`space.${m.role}`)}</span>
                    <CopyInvite
                      url={invitationURL(m)}
                      onCopy={onCopy}
                      disabled={busy}
                    />
                    <button
                      className="outline"
                      disabled={busy}
                      onClick={() => send({ kind: "revoke", value: m.id })}
                    >
                      {t("space.revoke")}
                    </button>
                  </div>
                ))}
              </section>
              <section>
                <h2>
                  {t("space.members")} <span>{roster.members.length}</span>
                </h2>
                {roster.members.map((m) => (
                  <div key={m.username} className={s.row}>
                    <span className={s.avatar}>
                      {m.username.slice(0, 1).toUpperCase()}
                    </span>
                    <strong>
                      {m.username}
                      {m.self && <small> · {t("space.you")}</small>}
                    </strong>
                    <RoleSelect
                      label={t("space.role") + " · " + m.username}
                      value={m.role}
                      disabled={busy || !!m.protected}
                      onChange={(role) =>
                        send({ kind: "role", value: m.username, role })
                      }
                    />
                    {!m.self && (
                      <button
                        className="outline"
                        disabled={busy}
                        onClick={() => {
                          clear();
                          ask({ kind: "remove", value: m.username });
                        }}
                      >
                        {t("space.remove")}
                      </button>
                    )}
                  </div>
                ))}
                {!canLeave && <p>{t("space.last")}</p>}
              </section>
            </>
          )
        )}
        {created && (
          <Modal
            title={t("invite.link")}
            onClose={() => {
              showLink(undefined);
              requestAnimationFrame(() => generate.current?.focus());
            }}
          >
            <p className={s.share}>
              {t("invite.share", {
                name: title,
                role: t(`space.${created.role}`),
              })}
            </p>
            <div className={s.linkBox}>
              <CopyInvite
                expanded
                url={invitationURL(created)}
                onCopy={onCopy}
                disabled={false}
              />
            </div>
          </Modal>
        )}
        {confirm && (
          <Modal title={t(`space.${confirm.kind}`)} onClose={cancel}>
            <p>
              {confirm.kind === "leave"
                ? t("space.leaveDetail", { name: title })
                : t("space.removeDetail", { name: confirm.value })}
            </p>
            {status}
            <div className="modal-footer">
              <button data-initial-focus onClick={cancel}>
                {t("shared.cancel")}
              </button>
              <button
                className="primary"
                disabled={busy}
                onClick={() => send(confirm)}
              >
                {t(`space.${confirm.kind}`)}
              </button>
            </div>
          </Modal>
        )}
      </main>
    </div>
  );
}

function CreatedAt({ value }: { value: number }) {
  const t = useText();
  const intl = useIntl();
  const [now, tick] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => tick(Date.now()), 60000);
    return () => clearInterval(timer);
  }, []);
  const minutes = Math.floor((now - value) / 60000);
  const when =
    minutes < 1
      ? t("invite.now")
      : minutes < 60
        ? intl.formatRelativeTime(-minutes, "minute")
        : minutes < 1440
          ? intl.formatRelativeTime(-Math.floor(minutes / 60), "hour")
          : intl.formatRelativeTime(-Math.floor(minutes / 1440), "day");
  return (
    <time
      dateTime={new Date(value).toISOString()}
      title={intl.formatDate(value, {
        dateStyle: "medium",
        timeStyle: "medium",
      })}
    >
      {t("invite.created", { when })}
    </time>
  );
}

function CopyInvite({
  expanded,
  url,
  onCopy,
  disabled,
}: {
  expanded?: boolean;
  url: string;
  onCopy: Props["onCopy"];
  disabled: boolean;
}) {
  const t = useText();
  const field = useRef<HTMLInputElement>(null);
  const [state, set] = useState<"idle" | "copying" | "done" | "manual">("idle");
  useEffect(() => {
    if (state !== "done") return;
    const timer = setTimeout(() => set("idle"), 2200);
    return () => clearTimeout(timer);
  }, [state]);
  return (
    <>
      {expanded && (
        <input
          ref={field}
          readOnly
          aria-label={t("invite.link")}
          value={url}
          onFocus={(e) => e.target.select()}
        />
      )}
      <button
        className={expanded ? "primary" : s.copy}
        disabled={disabled || state === "copying"}
        onClick={async () => {
          set("copying");
          try {
            await onCopy(url);
            set("done");
          } catch {
            set("manual");
            field.current?.focus();
            field.current?.select();
          }
        }}
      >
        {state === "done" ? <Check /> : <Copy />}
        <span aria-live="polite">
          {t(state === "done" ? "invite.copied" : "invite.copy")}
        </span>
      </button>
      {expanded && state === "manual" && (
        <p role="status">{t("invite.manual")}</p>
      )}
      {!expanded && state === "manual" && (
        <label className={s.manual}>
          {t("invite.manual")}
          <input
            autoFocus
            readOnly
            onFocus={(e) => e.target.select()}
            value={url}
          />
        </label>
      )}
    </>
  );
}
