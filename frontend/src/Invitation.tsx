import { useState } from "react";
import { CredentialFields } from "./SignIn";
import { Brand } from "./Controls";
import { useText } from "./i18n";
import { InvitationActions, type Role } from "./WorkspaceMenu";
import s from "./SignIn.module.css";

export type InviteProps = {
  name: string;
  from: string;
  role: Role;
  username?: string;
  existing?: boolean;
  signedIn?: string;
  invalid?: boolean;
  outcome?: "accept" | "decline";
  busy: boolean;
  error: boolean;
  onCredentials: (
    mode: "register" | "login",
    username: string,
    password: string,
  ) => void;
  onRespond: (answer: "accept" | "decline") => void;
  preview?: boolean;
};
export function Invitation({
  name,
  from,
  role,
  username,
  existing,
  signedIn,
  invalid,
  outcome,
  busy,
  error,
  onCredentials,
  onRespond,
  preview,
}: InviteProps) {
  const t = useText();
  const [register, toggle] = useState(!existing);
  return (
    <main className={s.login}>
      <div className={s.invitation} aria-busy={busy}>
        <Brand />
        {invalid ? (
          <>
            <h1>{t("invite.invalid")}</h1>
            <p>{t("invite.invalidHelp")}</p>
          </>
        ) : outcome ? (
          <h1 role="status">
            {outcome === "accept"
              ? t("invite.joined", { name })
              : t("invite.declined")}
          </h1>
        ) : (
          <>
            <h1>{t("invite.join", { name })}</h1>
            <p>{t("invite.offer", { from, role: t(`space.${role}`) })}</p>
            <p>{t(`space.${role}Hint`)}</p>
            {signedIn ? (
              <>
                <p>{t("invite.signed", { user: signedIn })}</p>
                <InvitationActions busy={busy} respond={onRespond} />
              </>
            ) : (
              <>
                {preview && <small>{t("invite.preview")}</small>}
                <form
                  key={String(register)}
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (busy) return;
                    const data = new FormData(e.currentTarget);
                    onCredentials(
                      register ? "register" : "login",
                      String(data.get("username")).trim(),
                      String(data.get("password")),
                    );
                  }}
                >
                  <CredentialFields
                    username={username}
                    register={register}
                    disabled={busy}
                  />
                  <button className="primary" disabled={busy}>
                    {t(register ? "invite.register" : "account.signIn")}
                  </button>
                </form>
                {!username && (
                  <button
                    className={s.changeMode}
                    disabled={busy}
                    onClick={() => toggle(!register)}
                  >
                    {t(register ? "invite.existing" : "invite.new")}
                  </button>
                )}
              </>
            )}
            {busy && <p role="status">{t("space.busy")}</p>}
            {error && !busy && <p role="alert">{t("invite.retry")}</p>}
          </>
        )}
      </div>
    </main>
  );
}
