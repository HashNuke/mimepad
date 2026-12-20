import { createRoot } from "react-dom/client";
import { useEffect, useState } from "react";
import { Localization, useText } from "./i18n";
import { SignIn } from "./SignIn";
import { Skeleton } from "./Controls";
import { setSession, request, RequestError, type User } from "./api";
import "./style.css";
import type { Theme } from "./Settings";
import { AccountPage } from "./AccountPage";
import { NotebookApp, Join } from "./NotebookApp";

Object.assign(window, { EXCALIDRAW_ASSET_PATH: location.origin + "/" });
function App({
  theme,
  setTheme,
}: {
  theme: Theme;
  setTheme: (theme: Theme) => void;
}) {
  const t = useText();
  const [user, setUser] = useState<User | null>();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [expired, setExpired] = useState(false);
  const [unavailable, setUnavailable] = useState(false);
  async function profile() {
    setUnavailable(false);
    try {
      const next = await request<User>("/api/session");
      setSession(next.session);
      try {
        setTheme(
          localStorage.getItem("mimepad-theme:" + next.username) === "dark"
            ? "dark"
            : "light",
        );
      } catch {
        setTheme("light");
      }
      setUser(next);
      setExpired(false);
    } catch (e) {
      if (e instanceof RequestError && e.status === 401) setUser(null);
      else setUnavailable(true);
    }
  }
  useEffect(() => {
    void profile();
    const expire = () => {
      setSession(null);
      setExpired(true);
    };
    window.addEventListener("mimepad-expired", expire);
    return () => window.removeEventListener("mimepad-expired", expire);
  }, []);
  async function login(username: string, password: string) {
    if (busy) return;
    setBusy(true);
    setFailed(false);
    try {
      await request("/api/session", "POST", { username, password });
      await profile();
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }
  async function logout() {
    await request("/api/session", "DELETE");
    setSession(null);
    history.replaceState(null, "", "/");
    setUser(null);
    setTheme("light");
    setExpired(false);
  }
  if (unavailable)
    return (
      <main role="alert">
        {t("library.failed")}{" "}
        <button onClick={() => void profile()}>{t("shared.retry")}</button>
      </main>
    );
  if (user === undefined) return <Skeleton label={t("library.load")} />;
  if (location.pathname === "/invite")
    return <Join user={expired ? null : user} profile={profile} />;
  return (
    <>
      {user &&
        (location.pathname === "/settings" ||
        location.pathname === "/settings/mcp" ? (
          !expired && (
            <AccountPage
              key={user.session}
              user={user}
              theme={theme}
              onThemeChange={(value) => {
                try {
                  localStorage.setItem("mimepad-theme:" + user.username, value);
                } catch {
                  /* Theme still applies for this session. */
                }
                setTheme(value);
              }}
            />
          )
        ) : (
          <NotebookApp
            user={user}
            theme={theme}
            expired={expired}
            key={user.username}
            onLogout={logout}
          />
        ))}
      {(!user || expired) && (
        <SignIn onSubmit={login} busy={busy} error={failed} />
      )}
    </>
  );
}
const locale = navigator.language.startsWith("es") ? "es" : "en";
document.documentElement.lang = locale;
function Root() {
  const [theme, setTheme] = useState<Theme>("light");
  return (
    <div className="mp" data-theme={theme}>
      <Localization locale={locale}>
        <App theme={theme} setTheme={setTheme} />
      </Localization>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<Root />);
