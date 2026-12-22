import test from "node:test";
import assert from "node:assert/strict";
import { deriveFolder } from "../src/deriveFolder.ts";
import { seal, unseal, KeyLifetime } from "../src/secretBox.ts";
test("one deadline across documents, no revival after idle or hidden expiry", () => {
  const clock = new KeyLifetime(15, 10, 0);
  assert(clock.touch(14 * 60000));
  assert(clock.touch(28 * 60000));
  assert(!clock.touch(43 * 60000));
  const hidden = new KeyLifetime(15, 10, 0);
  hidden.hide(60000);
  assert(!hidden.touch(9 * 60000));
  assert(!hidden.resume(11 * 60000));
});
test("wrapped folder and bound documents", async () => {
  const folder = { ws: "1", folder: crypto.randomUUID() };
  const pass = "disposable phrase only";
  const { key, salt, wrapped } = await deriveFolder(folder, pass);
  assert.equal(key.extractable, false);
  assert.equal(atob(wrapped).length, 92);
  await assert.rejects(deriveFolder({ ...folder, salt, wrapped }, "wrong"));
  const reopened = await deriveFolder({ ...folder, salt, wrapped }, pass);
  const ctx = ["1", folder.folder, "note", "abc", 1, "title"];
  const box = await seal(key, ctx, "private 文");
  assert.equal(await unseal(reopened.key, ctx, box), "private 文");
  assert.notEqual(await seal(key, ctx, "private 文"), box);
  for (let i = 0; i < ctx.length; i++)
    await assert.rejects(unseal(key, ctx.with(i, "changed"), box));
  await assert.rejects(unseal(key, ctx, box.slice(0, -8) + "AAAAAA=="));
});
import { sceneCodec } from "../src/drawings/secretScene.ts";
const { pack, unpack } = sceneCodec(seal, unseal);
import { root, random } from "../src/secretBox.ts";
test("authenticate the complete scene, reuse unchanged images, retain ciphertext drafts", async () => {
  const key = await root(random(32)),
    ctx = ["1", "folder", "drawing", "uid"];
  const photo = {
    id: "photo",
    dataURL: "data:image/png;base64,QUJD",
    mimeType: "image/png",
  };
  const scene = {
    elements: [
      { type: "image", fileId: "photo" },
      { type: "image", fileId: "photo" },
    ],
    files: { photo },
  };
  const first = await pack(key, ctx, scene, []);
  assert.equal(first.files.length, 1);
  assert(!JSON.stringify(first.files).includes("QUJD"));
  const reopened = await unpack(key, ctx, first.body, first.files);
  assert.deepEqual(reopened.files.photo, photo);
  const again = await pack(key, ctx, reopened, first.cache);
  assert.deepEqual(again.files, first.files);
  await assert.rejects(unpack(key, ctx, first.body, []));
  await assert.rejects(
    unpack(key, ctx.with(3, "other"), first.body, first.files),
  );
  photo.dataURL = "data:image/png;base64,REVG";
  const next = await pack(key, ctx, scene, again.cache);
  assert.notEqual(next.files[0].id, first.files[0].id);
  await assert.rejects(unpack(key, ctx, next.body, first.files));
});
import { scan, identity } from "../src/secretRecords.ts";
test("search decrypts notes and searches drawing titles only", async () => {
  const v = { ws: "1", folder: "f", key: await root(random(32)) };
  const doc = { title: "test", kind: "note", id: 1, uid: "a", revision: 1 };
  const payload = await seal(v.key, identity(v, doc), "SECRET marker");
  const docs = [
    { ...doc, payload },
    { ...doc, id: 2, kind: "drawing", title: "Marker" },
  ];
  const hits = await scan({ v, docs, query: "marker" });
  assert.equal(hits.length, 2);
  assert.equal(hits[0].payload, undefined);
  assert.equal(hits[1].excerpt, undefined);
});
test("file cache scoped by key and drawing, malformed images rejected", async () => {
  const key = await root(random(32)),
    ctx = ["a"];
  const photo = {
    id: "p",
    mimeType: "image/png",
    dataURL: "data:image/png;base64,QUJD",
  };
  const scene = {
    elements: [{ type: "image", fileId: "p" }],
    files: { p: photo },
  };
  const first = await pack(key, ctx, scene, []);
  for (const [k, c] of [
    [key, ["b"]],
    [await root(random(32)), ctx],
  ]) {
    const next = await pack(k, c, scene, first.cache);
    assert.notEqual(next.files[0].id, first.files[0].id);
  }
  for (const url of [
    "data:image/png;base64,bad %",
    "data:image/png;base64,",
    "data:image/gif;base64,QUJD",
  ]) {
    photo.dataURL = url;
    await assert.rejects(pack(key, ctx, scene, []));
  }
});
import { SecretQueue } from "../src/secretQueue.ts";
test("edits during a save take next revision, lock retains only sealed pending edit", async () => {
  const writes = [];
  let release;
  const first = new Promise((resolve) => {
    release = resolve;
  });
  const queue = new SecretQueue(
    async (change) => {
      writes.push(change);
      if (writes.length === 1) await first;
    },
    () => {},
  );
  queue.edit(async () => 1);
  const pending = queue.flush();
  await new Promise((resolve) => setTimeout(resolve, 10));
  queue.edit(async () => 2);
  release();
  assert(await pending);
  assert.deepEqual(writes, [1, 2]);
  queue.edit(async () => 3);
  const held = queue.stop();
  assert.equal(await held, 3);
  assert.deepEqual(writes, [1, 2]);
});
test("an edit while encrypting cannot invalidate the previous scene", async () => {
  const key = await root(random(32)),
    ctx = ["a"];
  const photo = {
    id: "p",
    mimeType: "image/png",
    dataURL: "data:image/png;base64,QUJD",
  };
  const scene = {
    elements: [{ type: "image", fileId: "p" }],
    files: { p: photo },
  };
  const pending = pack(key, ctx, scene, []);
  scene.elements[0].isDeleted = true;
  const { body, files } = await pending;
  await unpack(key, ctx, body, files);
});

test("large protected files preserve arbitrary bytes and reject changed file data", async () => {
  const { encode, decode } = await import("../src/secretBox.ts");
  const bytes = Uint8Array.from({ length: 2 ** 21 + 1 }, (_, i) => i % 256);
  const encoded = encode(bytes);
  assert.deepEqual(decode(encoded), bytes);
  assert.throws(() => decode("!not base64"));
  const file = {
    id: "image",
    name: "private-name.png",
    mimeType: "image/png",
    dataURL: "data:image/png;base64," + encoded,
  };
  const scene = {
    elements: [{ type: "image", fileId: file.id }],
    files: { image: file },
  };
  const key = await root(random(32));
  const ctx = ["workspace", "folder", "drawing", "uid"];
  const { body, files } = await pack(key, ctx, scene, []);
  assert(!body.includes(file.name));
  assert.deepEqual((await unpack(key, ctx, body, files)).files.image, file);
  const changed = decode(files[0].payload);
  changed[changed.length - 1] ^= 1;
  await assert.rejects(
    unpack(key, ctx, body, [{ ...files[0], payload: encode(changed) }]),
  );
});

test("locking during image decryption stops the rest of the scene", async () => {
  const key = await root(random(32));
  const stop = new AbortController();
  const ids = ["first", "second"];
  const files = ids.map((id) => ({ id, payload: id }));
  const body = JSON.stringify({
    elements: ids.map((fileId) => ({ type: "image", fileId })),
    manifest: ids.map((id) => [id, id]),
  });
  const calls = [];
  const codec = sceneCodec(seal, async (_, __, id) => {
    calls.push(id);
    stop.abort();
    return JSON.stringify({
      id,
      mimeType: "image/png",
      dataURL: "data:image/png;base64,QUJD",
    });
  });
  await assert.rejects(codec.unpack(key, [], body, files, stop.signal), {
    name: "AbortError",
  });
  assert.deepEqual(calls, ["first"]);
});

test("rapid drawing edits share pending image encryption and retry after failure", async () => {
  const key = await root(random(32));
  const ctx = ["workspace", "folder", "drawing", "uid"];
  const scene = {
    elements: [{ type: "image", fileId: "p" }],
    files: {
      p: {
        id: "p",
        mimeType: "image/png",
        dataURL: "data:image/png;base64,QUJD",
      },
    },
  };
  let calls = 0;
  const codec = sceneCodec(async (...args) => {
    if (++calls === 1) throw Error("failed seal");
    return seal(...args);
  }, unseal);
  await assert.rejects(codec.pack(key, ctx, scene, []));
  const edits = await Promise.all(
    Array.from({ length: 6 }, (_, x) => {
      scene.elements[0].x = x;
      return codec.pack(key, ctx, scene, []);
    }),
  );
  assert.equal(calls, 2);
  assert.equal(new Set(edits.map((e) => e.files[0].id)).size, 1);
  assert.deepEqual(
    edits.map((e) => JSON.parse(e.body).elements[0].x),
    [0, 1, 2, 3, 4, 5],
  );
});
