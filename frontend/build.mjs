import { cpSync } from "node:fs";
import { build } from "vite";
await build();
cpSync("node_modules/@excalidraw/excalidraw/dist/prod/fonts", "dist/fonts", {
  recursive: true,
});
