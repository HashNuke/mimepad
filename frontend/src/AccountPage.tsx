import { useEffect, useState, useRef } from "react";
import { request, RequestError, type User } from "./api";
import type { Account } from "./Connections";
import { Settings, type Theme } from "./Settings";

export function AccountPage({
  user,
  theme,
  onThemeChange,
}: {
  user: User;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
}) {
  const generation = useRef(0);
  const current = () =>
    location.pathname === "/settings/mcp"
      ? ("mcp" as const)
      : ("general" as const);
  const [section, change] = useState(current);
  useEffect(() => {
    const back = () => change(current());
    const verify = () => {
      void request<User>("/api/session")
        .then((profile) => {
          if (profile.session !== user.session) location.reload();
          else refresh((n) => n + 1);
        })
        .catch(() => {
          /* The shared request handler signals an expired session. */
        });
    };
    window.addEventListener("popstate", back);
    window.addEventListener("focus", verify);
    window.addEventListener("pageshow", verify);
    const interval = window.setInterval(verify, 30000);
    return () => {
      window.removeEventListener("popstate", back);
      window.removeEventListener("focus", verify);
      window.removeEventListener("pageshow", verify);
      window.clearInterval(interval);
    };
  }, [user.session]);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [attempt, retry] = useState(0);
  const [version, refresh] = useState(0);
  const [now, tick] = useState(Date.now);
  const [state, status] = useState<Account["state"]>("loading");
  const [data, setData] = useState<Pick<Account, "endpoint" | "grants">>({
    endpoint: user.endpoint,
    grants: [],
  });
  useEffect(() => {
    if (section !== "mcp") return;
    const controller = new AbortController();
    const start = generation.current;
    request<typeof data>(
      "/api/connections",
      "GET",
      undefined,
      controller.signal,
    )
      .then((result) => {
        if (start !== generation.current || controller.signal.aborted) return;
        setData(result);
        status(undefined);
        tick(Date.now());
      })
      .catch(() => {
        if (start === generation.current && !controller.signal.aborted)
          status("error");
      });
    const timer = window.setInterval(() => tick(Date.now()), 30000);
    return () => {
      controller.abort();
      window.clearInterval(timer);
    };
  }, [section, attempt, version]);
  const close = () => {
    if (!saving) location.assign("/");
  };
  const timeZone =
    user.timeZone ??
    Intl.DateTimeFormat()
      .resolvedOptions()
      .timeZone.replace(/^UTC$/, "Etc/UTC");
  return (
    <Settings
      account={{
        username: user.username,
        ...data,
        state,
        now,
        onRetry: () => {
          status("loading");
          retry((n) => n + 1);
        },
        onRevoke: async (id) => {
          try {
            await request(
              "/api/connections/" + encodeURIComponent(id),
              "DELETE",
            );
          } catch (error) {
            if (!(error instanceof RequestError && error.status === 404))
              throw error;
            refresh((n) => n + 1);
          }
          generation.current++;
          setData((previous) => ({
            ...previous,
            grants: previous.grants.filter((g) => g.id !== id),
          }));
          status("revoked");
          return true;
        },
      }}
      section={section}
      onSection={(next) => {
        if (saving || next === section) return;
        history.pushState(
          null,
          "",
          next === "mcp" ? "/settings/mcp" : "/settings",
        );
        change(next);
      }}
      theme={theme}
      timeZone={timeZone}
      busy={saving}
      failed={failed}
      onClose={close}
      onSave={async (zone, appearance) => {
        if (saving) return;
        setSaving(true);
        setFailed(false);
        try {
          if (zone !== timeZone)
            await request("/api/library", "POST", { op: "timeZone", zone });
          onThemeChange(appearance);
          location.assign("/");
        } catch {
          setFailed(true);
        } finally {
          setSaving(false);
        }
      }}
    />
  );
}
