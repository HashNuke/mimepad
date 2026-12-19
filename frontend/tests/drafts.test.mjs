import test from "node:test";
import assert from "node:assert/strict";
import { Draft } from "../src/draft.ts";

test("edits during a save use the next revision and survive switching notes", async () => {
  const writes = [];
  let release;
  const first = new Promise((ok) => {
    release = ok;
  });
  const draft = new Draft(
    "base",
    3,
    async (content, revision) => {
      writes.push({ content, revision });
      if (revision === 3) await first;
      return revision + 1;
    },
    () => {},
  );
  draft.edit("first");
  const pending = draft.flush();
  draft.edit("second");
  release();
  assert.equal(await pending, true);
  assert.deepEqual(writes, [
    { content: "first", revision: 3 },
    { content: "second", revision: 4 },
  ]);
  assert.equal(draft.state, "saved");
  assert.equal(draft.content, "second");
  assert.equal(draft.revision, 5);
});

test("conflicts retain the draft until resolved, failures retry without changing revisions", async () => {
  let attempt = 0;
  const draft = new Draft(
    "base",
    1,
    async (content, revision) => {
      attempt++;
      if (attempt === 1) throw new Error("offline");
      if (revision === 1)
        throw Object.assign(new Error("conflict"), { status: 409 });
      assert.equal(content, "draft");
      return revision + 1;
    },
    () => {},
  );
  draft.edit("draft");
  assert.equal(await draft.flush(), false);
  assert.equal(draft.state, "failed");
  assert.equal(await draft.flush(), false);
  assert.equal(draft.state, "conflict");
  assert.equal(draft.content, "draft");
  assert.equal(await draft.flush(), false);
  assert.equal(attempt, 2);
  draft.resolve("server edit", 2);
  assert.equal(await draft.flush(), true);
  assert.equal(draft.revision, 3);
});

test("unchanged text does not issue saves", async () => {
  const draft = new Draft(
    "one",
    1,
    async () => assert.fail("unnecessary write"),
    () => {},
  );
  draft.edit("one");
  assert.equal(await draft.flush(), true);
});

test("taking the server version never writes the discarded draft", async () => {
  const draft = new Draft(
    "base",
    3,
    async () => assert.fail("unexpected write"),
    () => {},
  );
  draft.edit("discard");
  draft.resolve("newer", 4, false);
  assert.equal(await draft.flush(), true);
  assert.equal(draft.content, "newer");
  assert.equal(draft.revision, 4);
});

test("tearing down an account cancels follow-up saves", async () => {
  const writes = [];
  let release;
  const first = new Promise((ok) => {
    release = ok;
  });
  const draft = new Draft(
    "base",
    3,
    async (content, revision) => {
      writes.push(content);
      await first;
      return revision + 1;
    },
    () => {},
  );
  draft.edit("first");
  const pending = draft.flush();
  draft.edit("second");
  draft.dispose();
  release();
  await pending;
  assert.deepEqual(writes, ["first"]);
});
