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

// Consent must work through tunnels that expose only OAuth and MCP routes.
await build({
  configFile: false,
  publicDir: false,
  esbuild: { jsx: "automatic" },
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  build: {
    lib: {
      entry: "src/authorize.tsx",
      formats: ["es"],
      fileName: () => "authorize.js",
      cssFileName: "authorize",
    },
    outDir: "dist/consent",
    emptyOutDir: true,
  },
});
