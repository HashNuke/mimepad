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

test("linked cards refresh only from matching active notes without mutating saved text", async () => {
  const { refreshCards, drawingIds } = await import("../src/scene.ts");
  const card = {
    type: "text",
    link: "/notes/4",
    text: "old",
    customData: { noteId: 4 },
  };
  const other = { ...card, link: "/notes/5" };
  const result = refreshCards(
    [card, other],
    [
      { kind: "drawing", id: 4, title: "wrong" },
      { kind: "note", id: 4, title: "Current", snippet: "Body" },
    ],
  );
  assert.equal(result[0].originalText, "Current\nBody");
  assert.equal(refreshCards([card], [], "Unavailable")[0].text, "Unavailable");
  assert.equal(card.text, "old");
  assert.equal(result[1], other);
  assert.deepEqual(
    drawingIds("![x](/drawings/3) ![](/drawings/3) [link](/drawings/1)"),
    [3],
  );
});
