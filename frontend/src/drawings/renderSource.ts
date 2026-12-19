import type { Format } from "./Drawing";
import { checkMermaid, csvSvg, plantLines, requireValid } from "./render";
import mathUrl from "mathjax/mml-svg.js?url";

async function plantSvg(source: string) {
  const lines = plantLines(source);
  const frame = document.createElement("iframe");
  frame.hidden = true;
  frame.sandbox.add("allow-scripts");
  frame.src = "/assets/plantuml/index.html";
  const channel = new MessageChannel();
  let timer: number | undefined;
  try {
    return await new Promise<string>((resolve, reject) => {
      const stop = () => reject(new Error("Cannot render diagram"));
      timer = window.setTimeout(stop, 8000);
      channel.port1.onmessage = ({ data }) => {
        // PlantUML also returns successful SVGs containing its syntax error screen.
        if (
          typeof data === "string" &&
          data.length <= 4_000_000 &&
          !/>PlantUML version [^<]+<\/text>/.test(data)
        )
          resolve(data);
        else stop();
      };
      frame.onerror = stop;
      // The sandboxed frame has an opaque origin. Only the transferred port can reply.
      frame.onload = () =>
        frame.contentWindow?.postMessage(lines, "*", [channel.port2]);
      document.body.appendChild(frame);
    });
  } finally {
    clearTimeout(timer);
    channel.port1.close();
    frame.remove();
  }
}

type MathEngine = {
  startup: { promise: Promise<void> };
  mathml2svgPromise: (s: string) => Promise<Element>;
};
let engine: Promise<MathEngine> | undefined;
function loadMath() {
  return (engine ??= new Promise<MathEngine>((resolve, reject) => {
    const script = document.createElement("script");
    Object.assign(window, {
      MathJax: {
        startup: { typeset: false },
        options: {
          menuOptions: {
            settings: { enrich: false, speech: false, braille: false },
          },
          enableMenu: false,
          enableExplorer: false,
          enableEnrichment: false,
          enableSpeech: false,
          enableBraille: false,
        },
        svg: { fontCache: "none" },
        loader: { paths: { "mathjax-newcm": "/fonts/mathjax" } },
      },
    });
    script.src = mathUrl;
    script.onload = () =>
      resolve((window as unknown as { MathJax: MathEngine }).MathJax);
    script.onerror = reject;
    document.head.appendChild(script);
  }));
}
async function math(source: string) {
  requireValid(!/<!|<\?/.test(source));
  const doc = new DOMParser().parseFromString(source, "application/xml");
  requireValid(doc.documentElement.tagName === "math");
  const nodes = doc.querySelectorAll("*");
  requireValid(nodes.length <= 500);
  for (const el of nodes) {
    requireValid(
      /^(math|m(?:i|n|o|text|row|sup|sub|subsup|sqrt|root|frac|over|under|underover|fenced|table|tr|td|space|style|multiscripts|prescripts|padded|phantom|enclose)|none)$/.test(
        el.tagName,
      ),
    );
    for (const attr of el.attributes)
      requireValid(
        /^(xmlns|display|mathvariant|stretchy|fence|separator|accent|accentunder|linethickness|open|close|separators|columnalign|rowalign|width|height|depth)$/.test(
          attr.name,
        ),
      );
  }
  const mj = await loadMath();
  await mj.startup.promise;
  const output = await mj.mathml2svgPromise(source);
  const svg = output.querySelector("svg");
  requireValid(svg && !output.querySelector('[data-mml-node="merror"]'));
  return svg.outerHTML;
}
const mermaidConfig = {
  startOnLoad: false,
  securityLevel: "strict",
  htmlLabels: false,
  flowchart: { curve: "linear", htmlLabels: false },
  maxEdges: 200,
  maxTextSize: 12000,
  suppressErrorRendering: true,
} as const;
async function mermaidSvg(source: string) {
  checkMermaid(source);
  const { default: mermaid } = await import("mermaid");
  mermaid.initialize(mermaidConfig);
  const host = document.createElement("div");
  host.style.cssText = "position:fixed;left:-100000px;top:0;visibility:hidden";
  document.body.appendChild(host);
  try {
    const result = await mermaid.render(
      "diagram" + crypto.randomUUID().replaceAll("-", ""),
      source,
      host,
    );
    return result.svg;
  } finally {
    host.remove();
  }
}
async function raster(source: string, formula: boolean) {
  const doc = new DOMParser().parseFromString(source, "image/svg+xml");
  const svg = doc.documentElement;
  requireValid(
    svg.localName === "svg" && !svg.querySelector("script,foreignObject,image"),
  );
  const bounds = svg.getAttribute("viewBox")?.trim().split(/[ ,]+/).map(Number);
  requireValid(bounds?.length === 4 && bounds.every(Number.isFinite));
  const [, , w, h] = bounds;
  requireValid(w > 0 && h > 0);
  const scale = Math.min(3000 / w, 3000 / h, formula ? 0.035 : 1.5);
  const width = Math.ceil(w * scale),
    height = Math.ceil(h * scale);
  svg.setAttribute("width", String(width));
  svg.setAttribute("height", String(height));
  svg.removeAttribute("style");
  const url = URL.createObjectURL(
    new Blob([new XMLSerializer().serializeToString(doc)], {
      type: "image/svg+xml",
    }),
  );
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = width + 24;
    canvas.height = height + 24;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(image, 12, 12, width, height);
    const data = canvas.toDataURL("image/png");
    requireValid(
      data.length < 11_000_000 && data.startsWith("data:image/png;"),
    );
    return {
      url: data,
      width: canvas.width / 1.5,
      height: canvas.height / 1.5,
    };
  } finally {
    URL.revokeObjectURL(url);
  }
}
async function shapes(source: string) {
  requireValid(/^\s*(flowchart|graph)\b/.test(source));
  const { parseMermaidToExcalidraw } =
    await import("@excalidraw/mermaid-to-excalidraw");
  const result = await parseMermaidToExcalidraw(source, mermaidConfig);
  requireValid(
    result.elements.length &&
      !result.elements.some((el) => el.type === "image"),
  );
  return result.elements;
}
async function render(format: Format, source: string) {
  requireValid(source.trim() && source.length <= 32000);
  const svg =
    format === "CSV" || format === "Chart"
      ? csvSvg(source, format === "Chart")
      : format === "PlantUML"
        ? await plantSvg(source)
        : format === "MathML"
          ? await math(source)
          : await mermaidSvg(source);
  const image = await raster(svg, format === "MathML");
  return {
    ...image,
    shapes: format === "Shapes" ? await shapes(source) : undefined,
  };
}

let diagrams = Promise.resolve();
export function renderSource(format: Format, source: string) {
  if (format !== "Mermaid" && format !== "Shapes")
    return render(format, source);
  // Both libraries initialize the same Mermaid instance.
  const result = diagrams.then(() => render(format, source));
  diagrams = result.then(
    () => {},
    () => {},
  );
  return result;
}
