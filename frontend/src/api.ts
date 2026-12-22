import type {
  DocumentItem,
  FolderColor,
  TrashEntry,
  LibraryProps,
} from "./types";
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
  secretTimers: { idle_minutes: number; hidden_minutes: number };
  endpoint: string;
  release: NonNullable<LibraryProps["release"]>;
  session: string;
  username: string;
  timeZone: string | null;
};
export function menuRelease(user: User, cached?: User) {
  return cached?.session === user.session ? cached.release : user.release;
}
export type Summary = Pick<
  DocumentItem,
  "kind" | "id" | "title" | "folder" | "starred" | "autoTitle"
> & {
  path?: string[];
  snippet: string;
  url: string;
  updated: number;
};
export type DocumentRecord = Summary & {
  revision: number;
  created: number;
  content: string;
  trashId?: number;
  links?: Record<string, string>;
  cards?: DocumentItem[];
};
export type FolderRow = {
  name: string;
  label: string;
  color: FolderColor;
  identity: string;
  hasChildren: boolean;
};
export type Snapshot = {
  cursor?: string | null;
  documents: Summary[];
  trashCount: number;
  trashMore: boolean;
  more: boolean;
  role: "viewer" | "editor" | "admin";
  address: string;
  folders: FolderRow[];
  trash: (Pick<TrashEntry, "kind" | "daysRemaining" | "folder" | "color"> & {
    id: number;
    originalFolderId: string;
    destination?: string[];
    path?: string[];
    documents: (Pick<DocumentItem, "kind" | "id" | "title" | "snippet"> & {
      url: string;
    })[];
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
  signal?: AbortSignal,
): Promise<T> {
  const authenticated =
    !["/api/session", "/api/register", "/api/invitation"].includes(path) ||
    method === "DELETE" ||
    (method === "GET" && !!session);
  const expected = session;
  if (authenticated && !expected) throw new RequestError(401);
  const multipart = body instanceof FormData;
  const response = await fetch(path, {
    method,
    signal,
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
    if (response.status === 404 && path.startsWith("/api/w/"))
      window.dispatchEvent(
        new CustomEvent("mimepad-check", { detail: path.split("/")[3] }),
      );
    if (response.status === 401 && authenticated)
      window.dispatchEvent(new Event("mimepad-expired"));
    throw new RequestError(response.status);
  }
  return response.status === 204 ? (undefined as T) : response.json();
}
export type Notebook = ReturnType<typeof notebook>;
export function notebook(id: string) {
  const root = "/api/w/" + id;
  const load = (
    params: Record<string, string | number> = {},
    signal?: AbortSignal,
  ) => {
    const query = new URLSearchParams(
      Object.entries(params).map(([k, v]) => [k, String(v)]),
    ).toString();
    return request<Snapshot>(
      root + "/library" + (query ? "?" + query : ""),
      "GET",
      undefined,
      signal,
    );
  };
  return {
    resolveImage(src: string, origin = location.origin) {
      const path = src.startsWith(origin + "/")
        ? src.slice(origin.length)
        : src;
      const match = path.match(/^\/api\/(?:w\/(\d+)\/)?attachments\/(\d+)$/);
      return match && (!match[1] || match[1] === id)
        ? root + "/attachments/" + match[2]
        : "";
    },
    image: (image: number) => root + "/attachments/" + image,
    load,
    page: (
      params: Record<string, string | number>,
      cursor: string | null | undefined,
      navigation: boolean,
      signal?: AbortSignal,
    ) =>
      load(
        {
          ...params,
          ...(cursor ? { cursor } : {}),
          navigation: String(navigation),
        },
        signal,
      ),
    children: async (parent: string, signal: AbortSignal) => {
      const params = new URLSearchParams({ children: parent });
      const data = await request<Pick<Snapshot, "folders">>(
        root + "/library?" + params,
        "GET",
        undefined,
        signal,
      );
      return data.folders;
    },
    read: (kind: string, id: number) =>
      request<DocumentRecord>(root + "/" + kind + "s/" + id),
    execute: (op: string, data: object, signal?: AbortSignal) =>
      request<{ id: number; revision: number; url: string; folder?: string }>(
        root + "/library",
        "POST",
        { op, ...data },
        signal,
      ),
    upload: async (file: Blob) => {
      const form = new FormData();
      form.append("file", file);
      const result = await request<{ attachment_id: number }>(
        root + "/attachments",
        "POST",
        form,
      );
      return result.attachment_id;
    },
  };
}
