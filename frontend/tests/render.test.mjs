import test from "node:test";
import assert from "node:assert/strict";
import { csvSvg, plantLines, checkMermaid } from "../src/drawings/render.ts";
test("table keeps quoted newlines, leading zeros and empty cells", () => {
  const data = csvSvg('ID,Text,Cost\n009,"red,\nblue",\n010,<script>,10');
  for (const part of ["009", "red,", "blue", "&lt;script&gt;"])
    assert.ok(data.includes(part));
  assert.throws(() => csvSvg("x,y\na"));
  assert.throws(() => csvSvg("x,y\na,NaN", true));
  assert.match(csvSvg("x,y\na,0\nb,12", true), />12</);
});
test("PlantUML passes local diagrams through and refuses external resources", () => {
  assert.deepEqual(plantLines("@startuml\r\nclass Order\r\n@enduml"), [
    "@startuml",
    "class Order",
    "@enduml",
  ]);
  for (const line of [
    "!include external",
    "!includeurl https://example.org",
    "<img:foo>",
    "!while true",
    "%load_json(x)",
  ])
    assert.throws(() => plantLines("@startuml\n" + line + "\n@enduml"));
});
test("private diagrams reject configuration and external content", () => {
  for (const bad of [
    "%%{init: {}}%%",
    "---\nconfig:",
    "graph LR\nclick A callback",
    "graph LR\nA[<img>]",
    "graph LR\nA@{ img: 'https://x' }",
  ])
    assert.throws(() => checkMermaid(bad));
  checkMermaid("flowchart LR\n A[Start] --> B[End]");
});

test("single-column CSV preserves empty quoted cells and semicolons", () => {
  const svg = csvSvg('Name\n"one;two"\n""\n');
  assert.ok(svg.includes("one;two"));
  assert.equal(svg.match(/<rect /g).length, 3);
});

test("resource-like suffixes in participant names are ordinary text", () => {
  assert.equal(
    plantLines(
      "@startuml\nApp -> Metadata: Read\nClient -> Profile: Save\n@enduml",
    ).length,
    4,
  );
});
