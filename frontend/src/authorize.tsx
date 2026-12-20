import { useState, type ComponentProps } from "react";
import { createRoot } from "react-dom/client";
import { Consent } from "./Consent";
import { Localization } from "./i18n";
import "./style.css";

type View = ComponentProps<typeof Consent>;
type Review = Pick<View, "workspaces" | "user"> & { ticket: string };
const root = document.getElementById("root")!;
const locale = navigator.language.startsWith("es") ? "es" : "en";
document.documentElement.lang = locale;

function Approval() {
  const [review, set] = useState<Review>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<View["error"]>();
  async function submit(decision: string, fields: Record<string, string> = {}) {
    if (busy) return;
    wait(true);
    fail(undefined);
    try {
      const response = await fetch(location.href, {
        method: "POST",
        headers: { Accept: "application/json" },
        body: new URLSearchParams({
          decision,
          ...(review ? { ticket: review.ticket } : {}),
          ...fields,
        }),
        redirect: "error",
        credentials: "omit",
      });
      if (!response.ok) {
        if (response.status === 409) {
          set(await response.json());
          fail("changed");
        } else {
          set(undefined);
          fail(decision === "signin" ? "signin" : "expired");
        }
        return;
      }
      const result = await response.json();
      if (result.redirect) {
        location.assign(result.redirect);
        return;
      }
      set(result);
    } catch {
      set(undefined);
      fail(decision === "signin" ? "signin" : "expired");
    } finally {
      wait(false);
    }
  }
  let theme = "light";
  try {
    if (
      review &&
      localStorage.getItem("mimepad-theme:" + review.user) === "dark"
    )
      theme = "dark";
  } catch {
    /* Storage may be disabled. */
  }
  return (
    <div className="mp" data-theme={theme}>
      <Localization locale={locale}>
        <Consent
          key={review?.ticket}
          clientId={root.dataset.client!}
          endpoint={root.dataset.endpoint!}
          logo={root.dataset.logo || undefined}
          workspaces={review?.workspaces ?? []}
          user={review?.user}
          busy={busy}
          error={error}
          onSignIn={(username, password) =>
            submit("signin", { username, password })
          }
          onAllow={(choice) =>
            submit("allow", { choice: JSON.stringify(choice) })
          }
          onDeny={() => submit("deny")}
        />
      </Localization>
    </div>
  );
}
createRoot(root).render(<Approval />);
