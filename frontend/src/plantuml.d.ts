declare module "@plantuml/core/viz-global.js";
declare module "@plantuml/core" {
  export function renderToString(
    lines: string[],
    ok: (value: string) => void,
    failed: () => void,
    options: { maxSvgSize: number },
  ): void;
}
