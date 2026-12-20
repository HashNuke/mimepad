import { useRef, useState } from "react";
import { Invitation, type InviteProps } from "./Invitation";

type Options = Partial<
  Pick<InviteProps, "username" | "existing" | "signedIn" | "invalid">
> & { failOnce?: boolean };
export function InvitationPreview({
  signedIn,
  username,
  existing,
  invalid,
  failOnce,
}: Options) {
  const data = new URLSearchParams(location.hash.slice(1));
  const role = data.get("role");
  const recipient = username || data.get("username") || undefined;
  const known = ["jules", "mira", "sam", "lin", "nora", "lucas"].includes(
    recipient?.toLowerCase() ?? "",
  );
  const [user, login] = useState(signedIn);
  const [outcome, set] = useState<"accept" | "decline">();
  const [busy, wait] = useState(false);
  const [error, fail] = useState(false);
  const shouldFail = useRef(failOnce);
  function simulate(done: () => void) {
    if (busy) return;
    wait(true);
    setTimeout(() => {
      wait(false);
      if (shouldFail.current) {
        shouldFail.current = false;
        fail(true);
        return;
      }
      fail(false);
      done();
    }, 180);
  }
  return (
    <Invitation
      name={data.get("workspace") || "Northstar"}
      from="mira"
      role={role === "admin" || role === "viewer" ? role : "editor"}
      signedIn={user}
      username={recipient}
      existing={existing ?? known}
      invalid={invalid}
      outcome={outcome}
      busy={busy}
      error={error}
      preview
      onCredentials={(_, name) => simulate(() => login(name))}
      onRespond={(answer) => simulate(() => set(answer))}
    />
  );
}
