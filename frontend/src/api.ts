import type { DocumentItem, FolderColor, TrashEntry, LibraryProps } from "./types";
let session: string | null = null;
export function setSession(next: string | null) {
  session = next;
}
export function captureSession() {
  const initial = session;
  if (!initial) throw new RequestError(401);
  return () => {
    if (initial !== session) throw new RequestError(401);
  };
}
export type User = {
  release: NonNullable<LibraryProps["release"]>;
  session: string;
  username: string;
  timeZone: string | null;
};
export function menuRelease(user: User, cached?: User) {
  return cached?.session === user.session ? cached.release : user.release;
}
export type DocumentRecord = Pick<
  DocumentItem,
  "kind" | "id" | "title" | "folder" | "starred" | "autoTitle"
> & {
  content: string;
  revision: number;
  created: number;
  updated: number;
};
export type Snapshot = {
  documents: DocumentRecord[];
  folders: { name: string; color: FolderColor }[];
  trash: (Pick<TrashEntry, "kind" | "daysRemaining" | "folder" | "color"> & {
    id: number;
    documents: Pick<DocumentItem, "kind" | "id" | "title">[];
  })[];
};
export class RequestError extends Error {
  status: number;
  constructor(status: number) {
    super("Request failed");
    this.status = status;
  }
}
export async function request<T>(
  path: string,
  method = "GET",
  body?: unknown,
): Promise<T> {
  const authenticated =
    path !== "/api/session" || method === "DELETE" || (method === "GET" && !!session);
  const expected = session;
  if (authenticated && !expected) throw new RequestError(401);
  const multipart = body instanceof FormData;
  const response = await fetch(path, {
    method,
    headers: {
      ...(body && !multipart ? { "Content-Type": "application/json" } : {}),
      ...(authenticated && expected ? { "X-Mimepad-Session": expected } : {}),
    },
    body: multipart ? body : JSON.stringify(body),
    credentials: "same-origin",
    mode: "same-origin",
    cache: "no-store",
  });
  if (authenticated && expected !== session) throw new RequestError(401);
  if (!response.ok) {
    if (response.status === 401 && authenticated)
      window.dispatchEvent(new Event("mimepad-expired"));
    throw new RequestError(response.status);
  }
  return response.status === 204 ? (undefined as T) : response.json();
}
export const load = () => request<Snapshot>("/api/library");
export const execute = (op: string, data: object) =>
  request<{ id: number; revision: number }>("/api/library", "POST", {
    op,
    ...data,
  });
export async function upload(file: Blob) {
  const form = new FormData();
  form.append("file", file);
  const result = await request<{ attachment_id: number }>(
    "/api/attachments",
    "POST",
    form,
  );
  return result.attachment_id;
}
