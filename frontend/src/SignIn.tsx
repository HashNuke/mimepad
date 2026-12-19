import { Brand } from "./Controls";
export function SignIn({
  onSubmit,
  busy,
  error,
}: {
  onSubmit: (username: string, password: string) => void;
  busy?: boolean;
  error?: string;
}) {
  return (
    <main className="login">
      <div>
        <Brand />
        <h1>Sign in</h1>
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
            Username
            <input name="username" required autoComplete="username" />
          </label>
          <label>
            Password
            <input
              type="password"
              name="password"
              required
              autoComplete="current-password"
            />
          </label>
          {error && <span role="alert">{error}</span>}
          <button disabled={busy} className="primary">
            {busy ? "Signing in…" : "Sign in"}
          </button>
        </form>
      </div>
    </main>
  );
}
