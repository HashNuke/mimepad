import { useEffect, useRef, useId, useState } from "react";
import { useIntl } from "react-intl";
import {
  autoUpdate,
  flip,
  offset,
  shift,
  useFloating,
} from "@floating-ui/react-dom";
import { Tabs } from "@base-ui/react/tabs";
import { Building2, Check, Copy, UserRound } from "lucide-react";
import { ClientIcon, Modal, Skeleton } from "./Controls";
import { useText } from "./i18n";
import s from "./Settings.module.css";
import layout from "./WorkspaceSettings.module.css";
type Grant = {
  id: string;
  name: string;
  clientId: string;
  logo?: string;
  connected: number | null;
  future: boolean;
  spaces: {
    personal?: boolean;
    name: string;
    folders: string[] | "all";
    unavailable?: boolean;
  }[];
};
export type Account = {
  username: string;
  endpoint: string;
  now: number;
  grants: Grant[];
  state?: "loading" | "error" | "revoked";
  onRetry: () => void;
  onRevoke: (id: string) => Promise<boolean>;
};
function ConnectedTime({ at, now }: { at: number; now: number }) {
  const t = useText(),
    intl = useIntl(),
    id = useId();
  const [hover, setHover] = useState(false),
    [focus, setFocus] = useState(false);
  const { refs, floatingStyles } = useFloating({
    placement: "top",
    middleware: [offset(6), flip(), shift({ padding: 8 })],
    whileElementsMounted: autoUpdate,
  });
  const seconds = (at - now) / 1000;
  const unit =
    Math.abs(seconds) >= 86400
      ? "day"
      : Math.abs(seconds) >= 3600
        ? "hour"
        : Math.abs(seconds) >= 60
          ? "minute"
          : "second";
  const time = intl.formatRelativeTime(
    Math.trunc(
      seconds / { day: 86400, hour: 3600, minute: 60, second: 1 }[unit],
    ),
    unit,
  );
  const iso = new Date(at).toISOString();
  return (
    <>
      <time
        ref={refs.setReference}
        dateTime={iso}
        tabIndex={0}
        aria-describedby={hover || focus ? id : undefined}
        onMouseEnter={() => setHover(true)}
        onMouseLeave={() => setHover(false)}
        onFocus={() => setFocus(true)}
        onBlur={() => setFocus(false)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            setFocus(false);
            setHover(false);
          }
        }}
      >
        {t("mcp.when", { time })}
      </time>
      {(hover || focus) && (
        <span
          ref={refs.setFloating}
          style={floatingStyles}
          id={id}
          role="tooltip"
          className={s.tip}
        >
          {iso.slice(0, 19).replace("T", " ")} UTC
        </span>
      )}
    </>
  );
}
function CopyCommand({ command }: { command: string }) {
  const t = useText();
  const [feedback, show] = useState<"copied" | "failed">();
  const timer = useRef<number>(undefined);
  const attempt = useRef(0);
  useEffect(
    () => () => {
      attempt.current++;
      window.clearTimeout(timer.current);
    },
    [],
  );
  async function copy() {
    const current = ++attempt.current;
    show(undefined);
    window.clearTimeout(timer.current);
    try {
      await navigator.clipboard.writeText(command);
      if (current !== attempt.current) return;
      show("copied");
      timer.current = window.setTimeout(() => show(undefined), 2000);
    } catch {
      if (current !== attempt.current) return;
      show("failed");
      timer.current = window.setTimeout(() => show(undefined), 5000);
    }
  }
  return (
    <>
      <div className={s.command}>
        <code>{command}</code>
        <button aria-label={t("mcp.copy")} onClick={copy}>
          {feedback === "copied" ? <Check /> : <Copy />}
        </button>
        {feedback === "failed" && (
          <span className={s.copyError} role="alert">
            {t("mcp.copyError")}
          </span>
        )}
      </div>
      <span role="status" className="sr">
        {feedback === "copied" ? t("mcp.copied") : ""}
      </span>
    </>
  );
}
export function Connections({ account }: { account: Account }) {
  const t = useText();
  const { endpoint, grants, state, onRetry, onRevoke, now } = account;
  const [grant, confirm] = useState<Grant>();
  const [busy, wait] = useState(false),
    [error, fail] = useState(false);
  const commands = [
    endpoint,
    "codex mcp add mimepad --url " +
      endpoint +
      "\ncodex mcp login mimepad --scopes notes",
    "claude mcp add --transport http mimepad " + endpoint,
    "opencode mcp add mimepad --url " +
      endpoint +
      "\nopencode mcp auth mimepad",
  ];
  async function revoke() {
    if (!grant || busy) return;
    wait(true);
    fail(false);
    try {
      if (await onRevoke(grant.id)) confirm(undefined);
      else fail(true);
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  return (
    <div className={s.connections}>
      <h2>{t("mcp.connect")}</h2>
      <Tabs.Root defaultValue={0}>
        <Tabs.List
          className={layout.methods + " " + s.tabs}
          aria-label={t("mcp.connect")}
        >
          {[t("space.general"), "Codex", "Claude Code", "OpenCode CLI"].map(
            (name, i) => (
              <Tabs.Tab value={i} key={name}>
                {name}
              </Tabs.Tab>
            ),
          )}
        </Tabs.List>
        {commands.map((command, i) => (
          <Tabs.Panel
            key={command}
            value={i}
            tabIndex={-1}
            className={s.instructions}
          >
            {i === 0 && <p>{t("mcp.general")}</p>}
            <CopyCommand command={command} />
            {i === 2 && <p>{t("mcp.claude")}</p>}
            <p>{t("mcp.verify")}</p>
          </Tabs.Panel>
        ))}
      </Tabs.Root>
      <h2>{t("mcp.connections")}</h2>
      {state === "revoked" && <p role="status">{t("mcp.revoked")}</p>}
      {state === "loading" ? (
        <Skeleton rows={3} label={t("mcp.load")} />
      ) : state === "error" ? (
        <div role="alert">
          {t("mcp.loadError")}
          <button onClick={onRetry}>{t("shared.retry")}</button>
        </div>
      ) : !grants.length ? (
        <p>{t("mcp.noClients")}</p>
      ) : (
        grants.map((g) => (
          <section className={s.grant} key={g.id}>
            <div className={s.name}>
              <ClientIcon src={g.logo} />
              <strong>{g.name}</strong>
              <button
                className={s.revoke}
                onClick={() => {
                  fail(false);
                  confirm(g);
                }}
              >
                {t("mcp.revoke")}
              </button>
            </div>
            <small>{g.clientId}</small>
            <small>
              {g.connected === null ? (
                t("mcp.unknown")
              ) : (
                <ConnectedTime at={g.connected} now={now} />
              )}
            </small>
            {g.future && <div>{t("mcp.all")}</div>}
            {g.spaces.map((space, index) => (
              <div className={s.scope} key={index}>
                <h3>
                  {space.personal ? (
                    <UserRound aria-hidden />
                  ) : (
                    <Building2 aria-hidden />
                  )}
                  {space.name}
                </h3>
                {space.unavailable ? (
                  <small>{t("mcp.unavailable")}</small>
                ) : space.folders === "all" ? (
                  <small>{t("mcp.every")}</small>
                ) : space.folders.length ? (
                  <ul aria-label={space.name}>
                    {space.folders.map((folder) => (
                      <li key={folder}>{folder}</li>
                    ))}
                  </ul>
                ) : (
                  <small>{t("mcp.none")}</small>
                )}
              </div>
            ))}
          </section>
        ))
      )}
      {grant && (
        <Modal
          title={t("mcp.confirm", { client: grant.name })}
          onClose={() => {
            if (!busy) confirm(undefined);
          }}
        >
          <p>{grant.clientId}</p>
          <p>{t("mcp.detail")}</p>
          {error && <p role="alert">{t("mcp.failed")}</p>}
          <div className={s.actions}>
            <button disabled={busy} onClick={() => confirm(undefined)}>
              {t("shared.cancel")}
            </button>
            <button className="primary" disabled={busy} onClick={revoke}>
              {t(busy ? "mcp.revoking" : "mcp.revoke")}
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
