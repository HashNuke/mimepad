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

type CardNote = { kind: string; id: number; title: string; snippet: string };
export function cardText(note: CardNote) {
  return [note.title, note.snippet.replace(/\s+/g, " ").trim().slice(0, 60)]
    .filter(Boolean)
    .join("\n");
}
export function refreshCards<
  T extends {
    type: string;
    link?: string | null;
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
      el.link !== "/notes/" + id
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
        markdown.matchAll(/!\[[^\]\n]*\]\(\/drawings\/(\d+)\)/g),
        (m) => Number(m[1]),
      ),
    ),
  ];
}
