import type {
  BinaryFiles,
  ExcalidrawProps,
} from "@excalidraw/excalidraw/types";

type Change = Parameters<NonNullable<ExcalidrawProps["onChange"]>>;
export type Scene = {
  elements: Change[0];
  files: BinaryFiles;
  appState?: Pick<
    Change[1],
    "viewBackgroundColor" | "gridSize" | "gridModeEnabled"
  >;
};
export type BlobBox = { id: string; payload: string };
export type CachedFile = {
  key: CryptoKey;
  scope: string;
  fileId: string;
  url: string;
  box: BlobBox;
};
function images(scene: Scene) {
  const ids = new Set<string>();
  for (const e of scene.elements) {
    if (e.type !== "image" || e.isDeleted) continue;
    if (!e.fileId) throw Error();
    ids.add(e.fileId);
  }
  return ids;
}
function checked(file: BinaryFiles[string], id: string) {
  if (
    file?.id !== id ||
    !file.dataURL.startsWith("data:" + file.mimeType + ";base64,") ||
    !/^data:image\/[a-z0-9.+-]+;base64,/i.test(file.dataURL)
  )
    throw Error();
  return file;
}
async function validateImage(url: string) {
  if (!atob(url.slice(url.indexOf(",") + 1)).length) throw Error();
  if (typeof Image !== "undefined") {
    const img = new Image();
    img.src = url;
    await img.decode();
  }
}
export function liveScene(
  elements: Change[0],
  state: Change[1],
  files: Change[2],
): Scene {
  const { viewBackgroundColor, gridSize, gridModeEnabled } = state;
  return {
    elements,
    files,
    appState: { viewBackgroundColor, gridSize, gridModeEnabled },
  };
}
export function sceneCodec(
  seal: (key: CryptoKey, ctx: string[], value: string) => Promise<string>,
  unseal: (key: CryptoKey, ctx: string[], value: string) => Promise<string>,
) {
  // One codec per editor. Pointer updates can arrive while a paste is sealing.
  const pending = new Map<
    string,
    {
      key: CryptoKey;
      scope: string;
      url: string;
      result: Promise<CachedFile>;
    }
  >();
  async function sealFile(
    key: CryptoKey,
    ctx: string[],
    file: BinaryFiles[string],
  ) {
    await validateImage(file.dataURL);
    const id = crypto.randomUUID();
    const payload = await seal(key, [...ctx, "file", id], JSON.stringify(file));
    return {
      key,
      scope: JSON.stringify(ctx),
      fileId: file.id,
      url: file.dataURL,
      box: { id, payload },
    };
  }
  async function pack(
    key: CryptoKey,
    ctx: string[],
    scene: Scene,
    previous: CachedFile[],
  ) {
    scene = structuredClone(scene);
    const scope = JSON.stringify(ctx);
    const cache: CachedFile[] = [];
    for (const fileId of images(scene)) {
      const file = checked(scene.files[fileId], fileId);
      const same = previous.find(
        (c) =>
          c.key === key &&
          c.scope === scope &&
          c.fileId === fileId &&
          c.url === file.dataURL,
      );
      if (same) {
        cache.push(same);
        continue;
      }
      const task = pending.get(fileId);
      if (
        task?.key === key &&
        task.scope === scope &&
        task.url === file.dataURL
      ) {
        cache.push(await task.result);
        continue;
      }
      const result = sealFile(key, ctx, file);
      pending.set(fileId, { key, scope, url: file.dataURL, result });
      try {
        cache.push(await result);
      } finally {
        if (pending.get(fileId)?.result === result) pending.delete(fileId);
      }
    }
    const body = JSON.stringify({
      elements: scene.elements,
      appState: scene.appState,
      manifest: cache.map((c) => [c.fileId, c.box.id]),
    });
    return { body, cache, files: cache.map((c) => c.box) };
  }
  async function unpack(
    key: CryptoKey,
    ctx: string[],
    body: string,
    boxes: BlobBox[],
    signal?: AbortSignal,
  ) {
    signal?.throwIfAborted();
    const { elements, appState, manifest } = JSON.parse(body);
    const scene: Scene = { elements, appState, files: Object.create(null) };
    const ids = images(scene);
    if (ids.size !== manifest.length || ids.size !== boxes.length)
      throw Error();
    const cache: CachedFile[] = [];
    for (const [fileId, id] of manifest) {
      const box = boxes.find((b) => b.id === id);
      if (!box || !ids.delete(fileId)) throw Error();
      const data = await unseal(key, [...ctx, "file", id], box.payload);
      signal?.throwIfAborted();
      const file = checked(JSON.parse(data), fileId);
      await validateImage(file.dataURL);
      signal?.throwIfAborted();
      scene.files[fileId] = file;
      cache.push({
        key,
        scope: JSON.stringify(ctx),
        fileId,
        url: file.dataURL,
        box,
      });
    }
    return { ...scene, cache };
  }

  return { pack, unpack };
}
