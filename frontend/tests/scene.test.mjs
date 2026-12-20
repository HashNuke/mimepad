import test from "node:test";
import assert from "node:assert/strict";
import { packScene } from "../src/drawings/scene.ts";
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
  const { refreshCards, drawingIds } = await import("../src/drawings/scene.ts");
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
    drawingIds(
      "![x](/drawings/3) ![](/drawings/3) [link](/drawings/1) ![](/w/design/drawings/4)",
    ),
    [3, 4],
  );
});

test("update only a single selected source image, never arbitrary shapes", async () => {
  const { selectedSource } = await import("../src/drawings/scene.ts");
  const image = {
    id: "source",
    type: "image",
    customData: { format: "Mermaid", source: "graph LR" },
  };
  const other = { id: "other", type: "text", customData: image.customData };
  assert.equal(selectedSource([image, other], { source: true }), image);
  assert.equal(
    selectedSource([image, other], { source: true, other: true }),
    undefined,
  );
  assert.equal(selectedSource([other], { other: true }), undefined);
  assert.equal(
    selectedSource([{ ...image, customData: { format: "bogus" } }], {
      source: true,
    }),
    undefined,
  );
});

test("place diagrams near viewport center without covering earlier inserts", async () => {
  const { placeInsert } = await import("../src/drawings/scene.ts");
  const rect = { x: 10, y: 15, width: 80, height: 70 };
  assert.deepEqual(placeInsert(50, 50, 80, 70, []), { x: 10, y: 15 });
  assert.ok(placeInsert(50, 50, 80, 70, [rect]).x >= 90);
});

test("redacted cards survive editor restore and retain their link marker", async () => {
  const { refreshCards } = await import("../src/drawings/scene.ts");
  const [card] = refreshCards(
    [
      {
        id: "item",
        type: "text",
        link: null,
        mimepadHiddenLink: true,
        text: "",
        originalText: "",
        customData: { noteId: 4 },
      },
    ],
    [],
    "Unavailable",
  );
  assert.equal(card.text, "Unavailable");
  assert.equal(card.originalText, card.text);
  assert.equal(card.mimepadHiddenLink, true);
});
