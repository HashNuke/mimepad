// Isolated classic script. PlantUML builds SVG nodes using the frame's DOM.
import * as Viz from "@plantuml/core/viz-global.js";
import { renderToString } from "@plantuml/core";
Object.assign(globalThis, { PLANTUML_VIZ: Viz });
window.addEventListener(
  "message",
  (event) => {
    if (
      event.source !== parent ||
      parent === window ||
      event.ports.length !== 1
    )
      return;
    const port = event.ports[0];
    renderToString(
      event.data,
      (svg: string) => port.postMessage(svg),
      () => port.postMessage(null),
      { maxSvgSize: 3000 },
    );
  },
  { once: true },
);
