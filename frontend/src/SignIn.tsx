import styles from "./SignIn.module.css";
import { useText } from "./i18n";
import { Brand, Skeleton } from "./Controls";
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
          <label>
            {t("account.user")}
            <input name="username" required autoComplete="username" />
          </label>
          <label>
            {t("account.password")}
            <input
              type="password"
              name="password"
              required
              autoComplete="current-password"
            />
          </label>
          {error && <span role="alert">{t("account.error")}</span>}
          {busy && <Skeleton label={t("account.signing")} />}
          <button disabled={busy} className="primary">
            {busy ? t("account.signing") : t("account.signIn")}
          </button>
        </form>
      </div>
    </main>
  );
}
