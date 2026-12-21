import { DetailTip } from "./DetailTip";
import { useState } from "react";
import { Boxes, Folder, UserRound } from "lucide-react";
import { Brand, ClientIcon, Skeleton } from "./Controls";
import { useText } from "./i18n";
import s from "./Consent.module.css";
type Workspace = {
  id: number;
  name: string;
  nested?: boolean;
  folders: { id: string; name: string }[];
};
type Selection = Record<number, string[] | "all">;
type Props = {
  clientId: string;
  logo?: string;
  endpoint: string;
  user?: string;
  workspaces: Workspace[];
  error?: "signin" | "expired" | "changed";
  loading?: boolean;
  busy?: boolean;
  onAllow: (
    choice: { future: true } | { future: false; selection: Selection },
  ) => void;
  onDeny: () => void;
  onSignIn: (username: string, password: string) => void;
};
export function Consent(props: Props) {
  // A changed identity or set of available permissions requires a fresh review.
  const key = JSON.stringify([
    props.user,
    props.clientId,
    props.endpoint,
    props.workspaces,
  ]);
  return <ConsentForm key={key} {...props} />;
}
function ConsentForm(props: Props) {
  const {
    user,
    clientId,
    endpoint,
    error,
    loading,
    busy,
    onAllow,
    onDeny,
    onSignIn,
    workspaces,
  } = props;
  const t = useText();
  const [future, setFuture] = useState(false);
  const [choices, set] = useState<Selection>({});
  function update(id: number, value: Selection[number] | undefined) {
    const next = { ...choices };
    if (value === undefined) delete next[id];
    else next[id] = value;
    set(next);
  }
  const host = new URL(clientId).host;
  const ready = !!user && !loading && error !== "expired";
  const chosen = workspaces.filter((w) => choices[w.id]);
  const valid =
    future ||
    (chosen.length > 0 &&
      chosen.every(
        (w) =>
          choices[w.id] === "all" ||
          w.folders.some((f) => choices[w.id].includes(f.id)),
      ));
  return (
    <div className={s.page}>
      <div className={s.wrap}>
        <header>
          <Brand />
          {user && (
            <span>
              <UserRound />
              {user}
            </span>
          )}
        </header>
        <main className={s.card}>
          {user && <h1>{t("mcp.title")}</h1>}
          <div className={s.client}>
            <ClientIcon src={props.logo} />
            {user ? (
              <strong>{host}</strong>
            ) : (
              <h1>{t("mcp.clientRequest", { client: host })}</h1>
            )}
            <DetailTip
              label={t("mcp.details", { client: host })}
              detail={
                <span className={s.detailsTip}>
                  <span>{t("mcp.document")}</span>
                  <bdi>{clientId}</bdi>
                  <span>{t("mcp.target")}</span>
                  <bdi>{endpoint}</bdi>
                </span>
              }
            />
          </div>
          {!user && error !== "expired" && (
            <div className={s.intro}>
              <p>{t("mcp.reviewSignIn")}</p>
              <h2>{t("mcp.signin")}</h2>
            </div>
          )}
          {error && (
            <p role="alert">
              {t(
                error === "signin"
                  ? "account.error"
                  : error === "expired"
                    ? "mcp.expired"
                    : "mcp.changed",
              )}
            </p>
          )}
          {error !== "expired" &&
            (!user ? (
              <form
                aria-label={t("mcp.signin")}
                onSubmit={(e) => {
                  e.preventDefault();
                  const data = new FormData(e.currentTarget);
                  if (!busy)
                    onSignIn(
                      String(data.get("username")),
                      String(data.get("password")),
                    );
                }}
              >
                <label>
                  {t("account.user")}
                  <input name="username" required autoComplete="username" />
                </label>
                <label>
                  {t("account.password")}
                  <input
                    name="password"
                    type="password"
                    required
                    autoComplete="current-password"
                  />
                </label>
                <footer>
                  <button type="button" disabled={busy} onClick={onDeny}>
                    {t("mcp.deny")}
                  </button>
                  <button className="primary" disabled={busy}>
                    {t(busy ? "account.signing" : "account.signIn")}
                  </button>
                </footer>
              </form>
            ) : (
              <>
                <p>{t("mcp.request")}</p>
                {loading ? (
                  <Skeleton label={t("mcp.loading")} rows={3} />
                ) : !workspaces.length ? (
                  <p>{t("mcp.empty")}</p>
                ) : (
                  <fieldset disabled={busy}>
                    <legend>{t("mcp.choose")}</legend>
                    <div className={s.mode}>
                      {[false, true].map((all) => (
                        <label key={String(all)}>
                          <input
                            type="radio"
                            name="coverage"
                            checked={future === all}
                            onChange={() => setFuture(all)}
                          />
                          {t(all ? "mcp.all" : "mcp.some")}
                        </label>
                      ))}
                    </div>
                    {future ? (
                      <p role="status">{t("mcp.future")}</p>
                    ) : (
                      <>
                        <div className={s.rows}>
                          {workspaces.map((w) => {
                            const value = choices[w.id];
                            return (
                              <section key={w.id} aria-label={w.name}>
                                <label>
                                  <input
                                    type="checkbox"
                                    checked={!!value}

                                    onChange={() =>
                                      update(w.id, value ? undefined : "all")
                                    }
                                  />
                                  <Boxes />
                                  {w.name}
                                </label>
                                {value && (
                                  <div className={s.details}>
                                    <div className={s.mode}>
                                      {["every", "pick"].map((key, i) => (
                                        <label key={key}>
                                          <input
                                            type="radio"
                                            name={"folder" + w.id}
                                            checked={
                                              i === 0
                                                ? value === "all"
                                                : value !== "all"
                                            }
                                            onChange={() =>
                                              update(w.id, i === 0 ? "all" : [])
                                            }
                                          />
                                          {t(
                                            i === 0 ? "mcp.every" : "mcp.pick",
                                          )}
                                        </label>
                                      ))}
                                    </div>
                                    {value !== "all" && (
                                      <div className={s.folders}>
                                        {w.nested && (
                                          <span className={s.exact}>
                                            {t("mcp.exact")}
                                          </span>
                                        )}
                                        {w.folders.length
                                          ? w.folders.map((f) => (
                                              <label key={f.id}>
                                                <input
                                                  type="checkbox"
                                                  checked={value.includes(f.id)}
                                                  onChange={(e) =>
                                                    update(
                                                      w.id,
                                                      e.target.checked
                                                        ? [...value, f.id]
                                                        : value.filter(
                                                            (id) => id !== f.id,
                                                          ),
                                                    )
                                                  }
                                                />
                                                <Folder />
                                                {f.name}
                                              </label>
                                            ))
                                          : t("mcp.none")}
                                      </div>
                                    )}
                                  </div>
                                )}
                              </section>
                            );
                          })}
                        </div>
                        {!valid && (
                          <p role="status">
                            {t(chosen.length ? "mcp.missing" : "mcp.hint")}
                          </p>
                        )}
                      </>
                    )}
                  </fieldset>
                )}
                <footer>
                  <button onClick={onDeny} disabled={busy}>
                    {t("mcp.deny")}
                  </button>
                  <button
                    className="primary"
                    disabled={busy || !ready || !valid}
                    onClick={() =>
                      onAllow(
                        future
                          ? { future: true }
                          : { future: false, selection: choices },
                      )
                    }
                  >
                    {t(busy ? "mcp.busy" : "mcp.allow")}
                  </button>
                </footer>
              </>
            ))}
        </main>
      </div>
    </div>
  );
}
