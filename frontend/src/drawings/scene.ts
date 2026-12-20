type Element = { type: string; isDeleted?: boolean; fileId?: string | null };
export async function packScene(
  elements: readonly Element[],
  state: {
    viewBackgroundColor: string;
    gridSize?: number | null;
    gridModeEnabled?: boolean;
  },
  known: Map<string, number>,
  upload: (fileId: string) => Promise<number>,
) {
  const attachments: Record<string, number> = Object.create(null);
  for (const element of elements) {
    if (element.isDeleted || element.type !== "image") continue;
    const id = element.fileId;
    if (!id) throw new Error("Missing file ID");
    let attachment = known.get(id);
    if (!attachment) {
      attachment = await upload(id);
      known.set(id, attachment);
    }
    attachments[id] = attachment;
  }
  const { viewBackgroundColor, gridSize, gridModeEnabled } = state;
  return JSON.stringify({
    elements,
    appState: { viewBackgroundColor, gridSize, gridModeEnabled },
    attachments,
  });
}

type CardNote = {
  sourceLink?: string;
  kind: string;
  id: number;
  title: string;
  snippet: string;
};
export function cardText(note: CardNote) {
  return [note.title, note.snippet.replace(/\s+/g, " ").trim().slice(0, 60)]
    .filter(Boolean)
    .join("\n");
}
export function refreshCards<
  T extends {
    type: string;
    link?: string | null;
    mimepadHiddenLink?: boolean;
    customData?: Record<string, unknown>;
  },
>(elements: readonly T[], docs: CardNote[], unavailable: string): T[] {
  const notes = new Map(
    docs.filter((d) => d.kind === "note").map((d) => [d.id, d]),
  );
  return elements.map((el) => {
    const id = el.customData?.noteId;
    const note = typeof id === "number" && notes.get(id);
    if (
      typeof id !== "number" ||
      el.type !== "text" ||
      (!el.mimepadHiddenLink &&
        el.link !== "/notes/" + id &&
        !(note && note.sourceLink && note.sourceLink === el.link))
    )
      return el;
    const text = note ? cardText(note) : unavailable;
    return { ...el, text, originalText: text };
  });
}
export function drawingIds(markdown: string) {
  return [
    ...new Set(
      Array.from(
        markdown.matchAll(
          /!\[[^\]\n]*\]\((?:https?:\/\/[^/\s]+)?\/(?:w\/[\w-]+\/)?drawings\/(\d+)\)/g,
        ),
        (m) => Number(m[1]),
      ),
    ),
  ];
}

export function selectedSource<
  T extends { id: string; type: string; customData?: Record<string, unknown> },
>(elements: readonly T[], selected: Readonly<Record<string, boolean>>) {
  const picked = elements.filter((el) => selected[el.id] === true);
  const el = picked[0],
    data = el?.customData;
  if (
    picked.length === 1 &&
    el.type === "image" &&
    typeof data?.source === "string" &&
    typeof data.format === "string" &&
    ["CSV", "Chart", "MathML", "Mermaid", "PlantUML"].includes(data.format)
  )
    return el;
}

export function placeInsert(
  cx: number,
  cy: number,
  width: number,
  height: number,
  existing: readonly { x: number; y: number; width: number; height: number }[],
) {
  const y = cy - height / 2;
  let x = cx - width / 2;
  for (const el of [...existing].sort((a, b) => a.x - b.x)) {
    if (
      el.y + el.height > y &&
      el.y < y + height &&
      el.x + el.width > x &&
      el.x < x + width
    )
      x = el.x + el.width + 36;
  }
  return { x, y };
}
