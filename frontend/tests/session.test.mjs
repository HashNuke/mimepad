import test from "node:test";
import assert from "node:assert/strict";
import { setSession, request, captureSession } from "../src/api.ts";

test("pending image work cannot switch accounts", () => {
  setSession("first");
  const guard = captureSession();
  guard();
  setSession("second");
  assert.throws(guard);
  setSession(null);
  assert.throws(captureSession);
});

test("logout from a stale tab triggers expiry", async (t) => {
  setSession("old");
  globalThis.window = new EventTarget();
  t.after(() => delete globalThis.window);
  let expired = false;
  window.addEventListener("mimepad-expired", () => (expired = true));
  t.mock.method(
    globalThis,
    "fetch",
    async () => new Response(null, { status: 401 }),
  );
  await assert.rejects(request("/api/session", "DELETE"));
  assert.equal(expired, true);
});

test("refreshing account metadata checks the active session", async (t) => {
  setSession("active");
  t.after(() => setSession(null));
  let tag;
  t.mock.method(globalThis, "fetch", async (_, options) => {
    tag = options.headers["X-Mimepad-Session"];
    return Response.json({});
  });
  await request("/api/session");
  assert.equal(tag, "active");
});

test("reauthentication discards stale account menu versions", async () => {
  const { menuRelease } = await import("../src/api.ts");
  const user = { session: "new", release: { current: "1.1.0" } };
  const cached = {
    session: "old",
    release: { current: "1.0.0", available: { version: "1.1.0" } },
  };
  assert.deepEqual(menuRelease(user, cached), user.release);
  assert.deepEqual(menuRelease(user, { ...cached, session: "new" }), cached.release);
});
