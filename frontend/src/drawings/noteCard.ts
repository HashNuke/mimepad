import {
  convertToExcalidrawElements,
  viewportCoordsToSceneCoords,
  CaptureUpdateAction,
} from "@excalidraw/excalidraw";
import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";
import { cardText } from "./scene";

export function insertNoteCard(
  board: ExcalidrawImperativeAPI,
  note: Parameters<typeof cardText>[0],
  point: { clientX: number; clientY: number },
) {
  const { x, y } = viewportCoordsToSceneCoords(point, board.getAppState());
  const elements = convertToExcalidrawElements([
    {
      type: "text",
      x,
      y,
      text: cardText(note),
      fontFamily: 3,
      customData: { noteId: note.id },
      link: "/notes/" + note.id,
    },
  ]);
  board.updateScene({
    elements: [...board.getSceneElements(), ...elements],
    captureUpdate: CaptureUpdateAction.IMMEDIATELY,
  });
  board.scrollToContent(elements);
}
