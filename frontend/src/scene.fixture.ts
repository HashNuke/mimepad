import {
  convertToExcalidrawElements,
  exportToSvg,
  ROUNDNESS,
  FONT_FAMILY,
} from "@excalidraw/excalidraw";
type Shape = NonNullable<
  Parameters<typeof convertToExcalidrawElements>[0]
>[number];
export function diagram(labels = ["Local store", "Sync queue", "Remote API"]) {
  const shapes: Shape[] = [];
  const colors = ["#d0bfff", "#ffec99", "#96f2d7"];
  labels.forEach((text, i) => {
    const x = i * 275;
    shapes.push({
      type: "rectangle",
      id: "box" + i,
      x,
      y: 60,
      width: 174,
      height: 88,
      strokeWidth: 2,
      roughness: 1.4,
      backgroundColor: colors[i],
      strokeColor: "#363149",
      fillStyle: "hachure",
      roundness: { type: ROUNDNESS.ADAPTIVE_RADIUS },
      label: { text, fontSize: 23, fontFamily: FONT_FAMILY.Virgil },
    });
    if (i < 2) {
      shapes.push({
        type: "arrow",
        x: x + 183,
        y: 104,
        strokeColor: "#443e57",
        points: [
          [0, 0],
          [83, 0],
        ],
        start: { id: "box" + i },
        end: { id: "box" + (i + 1) },
      });
      shapes.push({
        type: "text",
        x: x + 201,
        y: 70,
        text: i === 0 ? "write" : "sync",
        fontSize: 18,
        strokeColor: "#645b79",
        fontFamily: FONT_FAMILY.Virgil,
      });
    }
  });
  shapes.push({
    type: "arrow",
    x: 638,
    y: 161,
    points: [
      [0, 0],
      [-100, 45],
      [-450, 45],
      [-550, 0],
    ],
    strokeStyle: "dashed",
    strokeColor: "#6750ab",
    roundness: { type: ROUNDNESS.PROPORTIONAL_RADIUS },
    start: { id: "box2" },
    end: { id: "box0" },
  });
  shapes.push({
    type: "text",
    x: 287,
    y: 219,
    text: "acknowledge",
    fontSize: 19,
    strokeColor: "#634aa5",
    fontFamily: FONT_FAMILY.Virgil,
  });
  return convertToExcalidrawElements(shapes, { regenerateIds: false });
}
export async function thumbnail() {
  const svg = await exportToSvg({
    elements: diagram(),
    appState: { exportBackground: false },
    files: null,
    exportPadding: 8,
  });
  return URL.createObjectURL(
    new Blob([svg.outerHTML], { type: "image/svg+xml" }),
  );
}
