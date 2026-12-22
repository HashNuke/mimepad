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

// A self-contained image file referenced by a native, editable Excalidraw scene.
export function trailMap() {
  const file = {
    id: "lake-view",
    mimeType: "image/svg+xml",
    created: 1,
    dataURL:
      "data:image/svg+xml;base64," +
      btoa(
        '<svg xmlns="http://www.w3.org/2000/svg" width="360" height="210" viewBox="0 0 360 210"><rect width="360" height="210" fill="#cfe8ff"/><circle cx="266" cy="51" r="29" fill="#ffda79"/><path d="M0 130L105 28L170 110L222 58L360 147V210H0" fill="#618a86"/><path d="M68 64L105 28L135 66L108 54L93 62L84 54" fill="white"/><path d="M0 138Q55 98 144 129T360 105V210H0" fill="#235555"/><path d="M0 149H360V210H0" fill="#609cbd"/><path d="M217 158h64m-50 10h63m-88 12h60" stroke="#fff1ba" stroke-width="4"/></svg>',
      ),
  } as import("@excalidraw/excalidraw/types").BinaryFileData;
  const elements = convertToExcalidrawElements([
    {
      type: "image",
      fileId: file.id,
      status: "saved",
      x: 0,
      y: 0,
      width: 360,
      height: 210,
    },
    {
      type: "ellipse",
      x: 65,
      y: 93,
      width: 95,
      height: 60,
      strokeColor: "#6741d9",
      strokeWidth: 3,
    },
    {
      type: "arrow",
      x: 113,
      y: 230,
      points: [
        [0, 0],
        [-24, -37],
        [5, -78],
      ],
      strokeColor: "#6741d9",
    },
  ]);
  return { elements, files: { [file.id]: file }, scrollToContent: true };
}
