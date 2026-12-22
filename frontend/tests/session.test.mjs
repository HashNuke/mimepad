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
  assert.deepEqual(
    menuRelease(user, { ...cached, session: "new" }),
    cached.release,
  );
});

test("late saves keep their workspace and page parameters stay literal", async (t) => {
  const { notebook } = await import("../src/api.ts");
  setSession("first");
  t.after(() => setSession(null));
  const paths = [];
  t.mock.method(globalThis, "fetch", async (path) => {
    paths.push(path);
    return Response.json({});
  });
  const a = notebook("7"),
    b = notebook("8");
  await b.load({ query: "50%_ &", offset: 50 });
  await a.execute("save", { id: 12 });
  assert.equal(paths[0], "/api/w/8/library?query=50%25_+%26&offset=50");
  assert.equal(paths[1], "/api/w/7/library");
  assert.equal(a.image(2), "/api/w/7/attachments/2");
});

test("only legacy and current workspace attachment URLs resolve locally", async () => {
  const { notebook } = await import("../src/api.ts");
  const api = notebook("7");
  for (const src of [
    "/api/attachments/2",
    "https://pad.test/api/w/7/attachments/2",
  ])
    assert.equal(api.resolveImage(src, "https://pad.test"), api.image(2));
  for (const src of [
    "/api/w/8/attachments/2",
    "https://else.test/api/attachments/2",
  ])
    assert.equal(api.resolveImage(src, "https://pad.test"), "");
});

test("folder expansion requests exactly one parent and forwards cancellation", async (t) => {
  const { notebook } = await import("../src/api.ts");
  setSession("first");
  t.after(() => setSession(null));
  const controller = new AbortController();
  t.mock.method(globalThis, "fetch", async (path, options) => {
    assert.equal(path, "/api/w/8/library?children=R%26D+%25");
    assert.equal(options.signal, controller.signal);
    return Response.json({ folders: [] });
  });
  assert.deepEqual(
    await notebook("8").children("R&D %", controller.signal),
    [],
  );
});

test("the next document page uses the server cursor without requesting roots", async (t) => {
  const { notebook } = await import("../src/api.ts");
  setSession("first");
  t.after(() => setSession(null));
  t.mock.method(globalThis, "fetch", async (path) => {
    const params = new URL(path, "http://localhost").searchParams;
    assert.equal(params.get("cursor"), "next-page");
    assert.equal(params.get("navigation"), "false");
    assert.equal(params.get("folder"), "A");
    assert.equal(params.has("offset"), false);
    return Response.json({});
  });
  await notebook("8").page({ folder: "A" }, "next-page", false);
});
