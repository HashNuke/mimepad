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
