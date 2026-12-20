import styles from "./SignIn.module.css";
import { useText } from "./i18n";
import { Brand } from "./Controls";
export function SignIn({
  onSubmit,
  busy,
  error,
}: {
  onSubmit: (username: string, password: string) => void;
  busy?: boolean;
  error?: boolean;
}) {
  const t = useText();
  const rejected = error && !busy;
  return (
    <main className={styles.login}>
      <div>
        <Brand />
        <h1>{t("account.signIn")}</h1>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const data = new FormData(e.currentTarget);
            if (!busy)
              onSubmit(
                String(data.get("username")),
                String(data.get("password")),
              );
          }}
          aria-busy={busy}
        >
          <CredentialFields />
          <div className={styles.actions}>
            <button disabled={busy} className="primary">
              {busy ? t("account.signing") : t("account.signIn")}
            </button>
            {/* Keep the translated message in flow so its wrapped height is stable. */}
            <span
              className={styles.feedback}
              role={rejected ? "alert" : undefined}
              aria-hidden={!rejected}
            >
              {t("account.error")}
            </span>
          </div>
        </form>
        <span className="sr" role="status">
          {busy ? t("account.signing") : ""}
        </span>
      </div>
    </main>
  );
}

export function CredentialFields({
  username,
  register,
  disabled,
}: {
  username?: string;
  register?: boolean;
  disabled?: boolean;
}) {
  const t = useText();
  return (
    <>
      <label>
        {t("account.user")}
        <input
          name="username"
          defaultValue={username}
          pattern={register !== undefined ? ".*\\S.*" : undefined}
          readOnly={!!username}
          disabled={disabled}
          required
          autoComplete="username"
        />
      </label>
      <label>
        {t("account.password")}
        <input
          type="password"
          name="password"
          required
          autoComplete={register ? "new-password" : "current-password"}
          disabled={disabled}
        />
      </label>
    </>
  );
}
