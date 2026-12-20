import { cpSync } from "node:fs";
import { build } from "vite";
await build();
cpSync("node_modules/@excalidraw/excalidraw/dist/prod/fonts", "dist/fonts", {
  recursive: true,
});

cpSync(
  "node_modules/@mathjax/mathjax-newcm-font/svg",
  "dist/fonts/mathjax/svg",
  { recursive: true },
);

for (const [family, pkg] of [
  ["dm-sans", "@fontsource-variable/dm-sans"],
  ["dm-mono", "@fontsource/dm-mono"],
  ["inter", "@fontsource-variable/inter"],
]) {
  cpSync(`node_modules/${pkg}/LICENSE`, `dist/fonts/${family}-LICENSE.txt`);
}
