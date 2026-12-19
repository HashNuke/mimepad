import { build } from "vite";
import { writeFileSync, copyFileSync } from "node:fs";
const outDir = "public/assets/plantuml";
await build({
  configFile: false,
  publicDir: false,
  build: {
    outDir,
    emptyOutDir: true,
    minify: "esbuild",
    lib: {
      entry: "src/drawings/plantFrame.ts",
      name: "PlantFrame",
      formats: ["iife"],
      fileName: () => "frame.js",
    },
  },
});
writeFileSync(
  outDir + "/index.html",
  '<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'self\' \'wasm-unsafe-eval\'"><script src="frame.js"></script>',
);
copyFileSync("node_modules/@plantuml/core/LICENSE", outDir + "/LICENSE");
