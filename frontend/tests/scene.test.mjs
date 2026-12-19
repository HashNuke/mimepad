import test from "node:test";
import assert from "node:assert/strict";
import { packScene } from "../src/scene.ts";
test("retain active mappings across moves, omit file bytes and unused references", async () => {
  const image = { id: "img", type: "image", fileId: "f1", x: 12 };
  let calls = 0;
  const known = new Map([["f0", 1]]);
  const pack = (elements) =>
    packScene(
      elements,
      { viewBackgroundColor: "#fff", collaborators: "private" },
      known,
      async (file) => {
        assert.equal(file, "f1");
        calls++;
        return 7;
      },
    );
  const saved = JSON.parse(await pack([image]));
  assert.deepEqual(saved.attachments, { f1: 7 });
  assert.deepEqual(saved.appState, { viewBackgroundColor: "#fff" });
  assert.deepEqual(saved.elements, [image]);
  await pack([{ ...image, x: 100 }]);
  const deleted = JSON.parse(await pack([{ ...image, isDeleted: true }]));
  assert.deepEqual(deleted.attachments, {});
  assert.equal(calls, 1);
});
