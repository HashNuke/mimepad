import { request, RequestError } from "./api";
import type { deriveFolder } from "./deriveFolder";
import type { Meta, Page, Vault } from "./secretRecords";
import type { Scan } from "./SecretFolder";
export type Folder = {
  number: number;
  folder: string;
  name: string;
  salt: string;
  wrapped: string;
  version: number;
};
export type Link = Pick<Meta, "uid" | "id" | "kind" | "url"> & {
  folder: string;
};
export type Progress = { done: number; total: number; state: Scan };
export const endpoint =
  (ws: string) =>
  <T>(body: object, signal?: AbortSignal) =>
    request<T>("/api/w/" + ws + "/secrets", "POST", body, signal);
class InvalidRecord extends Error {}
function worker() {
  return new Worker(new URL("./secret.worker.ts", import.meta.url), {
    type: "module",
  });
}
function run<T>(task: Worker, input: object, signal: AbortSignal) {
  return new Promise<T>((resolve, reject) => {
    signal.throwIfAborted();
    const cancel = () => {
      task.terminate();
      reject(Error());
    };
    signal.addEventListener("abort", cancel, { once: true });
    task.onerror = () => {
      signal.removeEventListener("abort", cancel);
      reject(Error());
    };
    task.onmessage = ({ data }) => {
      signal.removeEventListener("abort", cancel);
      if (data === null) reject(new InvalidRecord());
      else resolve(data);
    };
    task.postMessage(input);
  });
}
export async function derive(
  folder: { ws: string; folder: string; salt?: string; wrapped?: string },
  password: string,
  signal: AbortSignal,
) {
  const task = worker();
  try {
    return await run<Awaited<ReturnType<typeof deriveFolder>>>(
      task,
      { folder, password },
      signal,
    );
  } finally {
    task.terminate();
  }
}
export async function searchFolder(
  v: Vault,
  query: string,
  signal: AbortSignal,
  lost: () => void,
  update: (s: Progress, docs: Meta[]) => void,
) {
  if (!query.trim() || signal.aborted) return;
  let generation: number | undefined,
    cursor: string | undefined,
    done = 0,
    total = 0;
  const hits: Meta[] = [];
  const report = (state: Scan) => {
    if (!signal.aborted) update({ state, done, total }, hits.slice(0, 100));
  };
  const task = worker(),
    post = endpoint(v.ws);
  try {
    do {
      const page: Page = await post<Page>(
        { op: "page", folder: v.folder, scan: true, cursor },
        signal,
      );
      generation ??= page.generation;
      if (page.generation !== generation) return report("changed");
      total = page.total ?? total;
      const results = await run<Meta[]>(
        task,
        { v, query, docs: page.documents },
        signal,
      );
      if (hits.length <= 100) hits.push(...results);
      done += page.documents.length;
      cursor = page.cursor;
      report("scanning");
    } while (cursor);
    const last = await post<{ generation: number }>(
      { op: "check", folder: v.folder },
      signal,
    );
    report(
      last.generation !== generation || done !== total
        ? "changed"
        : hits.length > 100
          ? "limited"
          : "complete",
    );
  } catch (e) {
    if (signal.aborted) return;
    if (e instanceof RequestError && [401, 403, 404].includes(e.status)) {
      lost();
      return;
    }
    report(e instanceof InvalidRecord ? "unavailable" : "offline");
  } finally {
    task.terminate();
  }
}
