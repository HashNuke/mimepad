import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import ts from "typescript";
const root = new URL("../src/", import.meta.url);
function imports(file) {
  return ts
    .preProcessFile(readFileSync(new URL(file, root), "utf8"), true, true)
    .importedFiles.map((m) => m.fileName);
}
test("drawing extensions use only shared presentation dependencies and expose one public entry", () => {
  const files = readdirSync(root, { recursive: true }).filter((f) =>
    /\.tsx?$/.test(f),
  );
  assert.ok(files.includes("drawings/index.ts"));
  for (const file of files)
    for (const path of imports(file)) {
      if (file.startsWith("drawings/")) {
        if (path.startsWith(".."))
          assert.ok(
            ["../i18n", "../Controls", "../types"].includes(path),
            file + " imports " + path,
          );
      } else {
        if (!/\.(stories|fixture)\./.test(file))
          assert.notEqual(path, "@excalidraw/excalidraw", file);
        assert.ok(
          !path.startsWith("./drawings/"),
          file + " bypasses the entry point",
        );
      }
    }
});
