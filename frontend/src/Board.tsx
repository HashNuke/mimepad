import { useMemo, useEffect, useRef, useState } from "react";

import type {
  BinaryFileData,
  BinaryFiles,
  ExcalidrawImperativeAPI,
  ExcalidrawInitialDataState,
} from "@excalidraw/excalidraw/types";

import { useText } from "./i18n";
import { Skeleton } from "./Controls";
import { captureSession, type Notebook } from "./api";
import type { Draft } from "./draft";
import {
  Drawing,
  BoardInsert,
  insertNoteCard,
  restoreBoard,
  boardThumbnail,
  drawingIds,
  packScene,
} from "./drawings";
import type { DocumentItem } from "./types";

type Scene = ExcalidrawInitialDataState & {
  attachments?: Record<string, number>;
};
export class BoardFiles {
  api: Notebook;
  constructor(api: Notebook) {
    this.api = api;
  }
  assets: BinaryFiles = Object.create(null);
  known = new Map<string, number>();
  async load(scene: Scene) {
    for (const [file, id] of Object.entries(scene.attachments ?? {})) {
      if (!Number.isSafeInteger(id) || id < 1)
        throw new Error("Invalid attachment");
      if (this.known.get(file) === id && this.assets[file]) continue;
      const res = await fetch(this.api.image(id), {
        mode: "same-origin",
      });
      if (!res.ok) throw new Error("Cannot load image");
      const blob = await res.blob();
      const dataURL = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result));
        reader.onerror = () => reject(reader.error);
        reader.readAsDataURL(blob);
      });
      this.known.set(file, id);
      this.assets[file] = {
        dataURL,
        id: file,
        mimeType: blob.type,
        created: Date.now(),
      } as BinaryFileData;
    }
  }
  async pack(source: string) {
    const check = captureSession();
    const scene = JSON.parse(source);
    return packScene(
      scene.elements,
      scene.appState,
      this.known,
      async (file) => {
        const url = this.assets[file]?.dataURL;
        if (!url?.startsWith("data:image/")) throw new Error("Missing file");
        const blob = await (await fetch(url)).blob();
        check();
        return this.api.upload(blob);
      },
    );
  }
}

export function useThumbnails(
  api: Notebook,
  markdown: string,
  documents: DocumentItem[],
  records?: {
    kind: string;
    id: number;
    title: string;
    content: string;
    revision: number;
  }[],
) {
  const [urls, setUrls] = useState(new Map<number, string>());
  const t = useText();
  const missing = t("drawing.unavailable");
  const ids = drawingIds(markdown).join(",");
  const targets = useMemo(() => {
    const notes = new Set<number>();
    const drawings = ids
      .split(",")
      .map(Number)
      .map((id) => records?.find((d) => d.kind === "drawing" && d.id === id))
      .filter((d) => !!d);
    for (const d of drawings) {
      try {
        const raw: Scene = JSON.parse(d.content);
        for (const el of raw.elements ?? [])
          if (typeof el.customData?.noteId === "number")
            notes.add(el.customData.noteId);
      } catch {
        /* Ignore incomplete scenes. */
      }
    }
    return JSON.stringify([
      drawings.map((d) => [d.id, d.revision]),
      records
        ?.filter((d) => d.kind === "note" && notes.has(d.id))
        .map((d) => [d.id, d.revision, d.title]),
    ]);
  }, [ids, records]);
  useEffect(() => {
    let disposed = false;
    const generated = new Map<number, string>();
    setUrls(new Map());
    async function render() {
      if (!ids) return;
      for (const id of ids.split(",").map(Number)) {
        if (disposed) return;
        const doc = records?.find((d) => d.kind === "drawing" && d.id === id);
        if (!doc) continue;
        try {
          const raw: Scene = JSON.parse(doc.content);
          const files = new BoardFiles(api);
          await files.load(raw);
          if (disposed) return;
          const blob = await boardThumbnail(
            raw,
            files.assets,
            documents,
            missing,
          );
          if (disposed) return;
          generated.set(id, URL.createObjectURL(blob));
          setUrls(new Map(generated));
        } catch {
          /* Keep the editable link if this board cannot be previewed. */
        }
      }
    }
    void render();
    return () => {
      disposed = true;
      generated.forEach((url) => URL.revokeObjectURL(url));
    };
  }, [targets, missing]);
  return urls;
}

export function Board({
  readonly = false,
  draft,
  files,
  theme,
  insert,
  close,
  onCompare,
  documents,
  open,
}: {
  readonly?: boolean;
  draft: Draft;
  files: BoardFiles;
  theme: "light" | "dark";
  insert: boolean;
  close: () => void;
  onCompare: () => void;
  documents: DocumentItem[];
  open: (doc: DocumentItem) => void;
}) {
  const t = useText();
  const [scene, setScene] = useState<Scene>();
  const [failed, fail] = useState(false);
  const api = useRef<ExcalidrawImperativeAPI | null>(null);
  const version = useRef<string>(undefined);
  const load = async () => {
    fail(false);
    try {
      const raw: Scene = JSON.parse(draft.content);
      await files.load(raw);
      setScene(
        restoreBoard(raw, files.assets, documents, t("drawing.unavailable")),
      );
    } catch {
      fail(true);
    }
  };
  useEffect(() => {
    void load();
  }, [files]);
  if (failed) return <button onClick={load}>{t("library.retry")}</button>;
  if (!scene) return <Skeleton label={t("library.load")} />;
  return (
    <>
      {draft.state === "failed" && (
        <button onClick={() => void draft.flush()}>{t("shared.retry")}</button>
      )}
      {draft.state === "conflict" && (
        <button onClick={onCompare}>{t("note.compare")}</button>
      )}
      <div
        className="board"
        style={{ display: "flex" }}
        onDragOverCapture={(e) => {
          if (e.dataTransfer.types.includes("application/x-mimepad-note"))
            e.preventDefault();
        }}
        onDropCapture={(e) => {
          const id = Number(
            e.dataTransfer.getData("application/x-mimepad-note"),
          );
          const note = documents.find((d) => d.kind === "note" && d.id === id);
          if (readonly || !note || !api.current) return;
          e.preventDefault();
          e.stopPropagation();
          insertNoteCard(api.current, note, e);
        }}
      >
        <Drawing
          viewModeEnabled={readonly}
          initialData={scene}
          theme={theme}
          excalidrawAPI={(instance) => {
            api.current = instance;
          }}
          onLinkOpen={(el, event) => {
            const note = documents.find(
              (d) =>
                d.kind === "note" &&
                (el.link === "/notes/" + d.id ||
                  (!!d.sourceLink && el.link === d.sourceLink)),
            );
            if (note) {
              event.preventDefault();
              open(note);
            }
          }}
          onChange={(elements, state, assets) => {
            if (readonly) return;
            const { viewBackgroundColor, gridSize, gridModeEnabled } = state;
            const signature = JSON.stringify([
              viewBackgroundColor,
              gridSize,
              gridModeEnabled,
              elements.map((el) => [
                el.id,
                el.version,
                el.versionNonce,
                el.isDeleted,
              ]),
            ]);
            const last = version.current;
            version.current = signature;
            if (!last || last === signature) return;
            Object.assign(files.assets, assets);
            draft.edit(
              JSON.stringify({
                elements,
                appState: { viewBackgroundColor, gridSize, gridModeEnabled },
              }),
            );
          }}
        />
      </div>
      {insert && <BoardInsert api={api} close={close} />}
    </>
  );
}
