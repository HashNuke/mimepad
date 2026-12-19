import { useCallback, useRef, useState, type RefObject } from "react";
import {
  convertToExcalidrawElements,
  getCommonBounds,
  newElementWith,
  viewportCoordsToSceneCoords,
  CaptureUpdateAction,
} from "@excalidraw/excalidraw";
import type {
  ExcalidrawImperativeAPI,
  BinaryFileData,
} from "@excalidraw/excalidraw/types";
import { InsertSource, type Format } from "./Drawing";
import { renderSource } from "./renderSource";
import { selectedSource, placeInsert } from "./scene";
import { useText } from "../i18n";

export function BoardInsert({
  api,
  close,
  source = "",
}: {
  api: RefObject<ExcalidrawImperativeAPI | null>;
  close: () => void;
  source?: string;
}) {
  const preview = useText()("drawing.preview");
  const [target] = useState(() => {
    const board = api.current;
    return (
      board &&
      selectedSource(
        board.getSceneElements(),
        board.getAppState().selectedElementIds,
      )
    );
  });
  const prepared = useRef<Awaited<ReturnType<typeof renderSource>> | undefined>(
    undefined,
  );
  const generation = useRef(0);
  const prepare = useCallback(
    async (format: Format, value: string) => {
      const ticket = ++generation.current;
      const rendered = await renderSource(format, value);
      if (ticket !== generation.current) return null;
      prepared.current = rendered;
      return <img alt={preview} src={rendered.url} />;
    },
    [preview],
  );
  function insert(format: Format, value: string) {
    const board = api.current;
    const output = prepared.current;
    if (!board || !output) return;
    const existing = board.getSceneElements();
    const state = board.getAppState();
    const { x, y } = viewportCoordsToSceneCoords(
      {
        clientX: state.offsetLeft + state.width / 2,
        clientY: state.offsetTop + state.height / 2,
      },
      state,
    );
    const customData = { format, source: value };
    const apply = (elements: typeof existing) =>
      board.updateScene({
        elements,
        captureUpdate: CaptureUpdateAction.IMMEDIATELY,
      });
    if (output.shapes) {
      const raw = convertToExcalidrawElements(output.shapes);
      const [left, top, right, bottom] = getCommonBounds(raw);
      const pos = placeInsert(x, y, right - left, bottom - top, existing);
      const shapes = raw.map((el) =>
        newElementWith(el, {
          x: el.x + pos.x - left,
          y: el.y + pos.y - top,
          customData: { ...el.customData, ...customData },
        }),
      );
      apply([...existing, ...shapes]);
      board.scrollToContent(shapes);
    } else {
      const file = {
        id: crypto.randomUUID(),
        dataURL: output.url,
        mimeType: "image/png",
        created: Date.now(),
      } as BinaryFileData;
      board.addFiles([file]);
      if (target) {
        apply(
          existing.map((el) =>
            el.id === target.id && el.type === "image"
              ? newElementWith(el, {
                  fileId: file.id,
                  crop: null,
                  height: (el.width * output.height) / output.width,
                  status: "saved",
                  customData: { ...el.customData, ...customData },
                })
              : el,
          ),
        );
      } else {
        const { width, height } = output;
        const elements = convertToExcalidrawElements([
          {
            type: "image",
            ...placeInsert(x, y, width, height, existing),
            width,
            height,
            fileId: file.id,
            status: "saved",
            customData,
          },
        ]);
        apply([...existing, ...elements]);
        board.scrollToContent(elements);
      }
    }
    close();
  }
  return (
    <InsertSource
      format={(target?.customData?.format as Format) ?? "CSV"}
      source={target?.customData?.source ?? source}
      editing={!!target}
      prepare={prepare}
      onInsert={insert}
      onClose={close}
    />
  );
}
