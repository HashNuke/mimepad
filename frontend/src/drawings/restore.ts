import { exportToBlob, restoreElements } from "@excalidraw/excalidraw";
import type {
  ExcalidrawInitialDataState,
  BinaryFiles,
} from "@excalidraw/excalidraw/types";
import { refreshCards } from "./scene";
import type { DocumentItem } from "../types";

export function restoreBoard(
  raw: ExcalidrawInitialDataState,
  files: BinaryFiles,
  notes: DocumentItem[],
  missing: string,
) {
  return {
    ...raw,
    elements: restoreElements(
      refreshCards(raw.elements ?? [], notes, missing),
      null,
      { refreshDimensions: true },
    ),
    files,
    scrollToContent: true,
  };
}
export function boardThumbnail(...args: Parameters<typeof restoreBoard>) {
  const { elements, files, appState } = restoreBoard(...args);
  return exportToBlob({
    elements,
    files,
    appState: { viewBackgroundColor: appState?.viewBackgroundColor },
    mimeType: "image/png",
    maxWidthOrHeight: 720,
  });
}
