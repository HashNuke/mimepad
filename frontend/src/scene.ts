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
