import {
  sceneCodec,
  type BlobBox,
  type Scene,
  type CachedFile,
} from "./drawings";
import { RequestError } from "./api";
import { endpoint } from "./secretClient";
import { context, identity, type Meta, type Vault } from "./secretRecords";
import { SecretQueue } from "./secretQueue";
import { seal, unseal } from "./secretBox";
import type { SaveState } from "./types";
const { unpack } = sceneCodec(seal, unseal);
export type Sealed = Meta & { payload: string; files: BlobBox[] };
export type Working = {
  meta: Meta;
  body: string;
  scene?: Scene;
  cache: CachedFile[];
};
export async function reveal(
  v: Vault,
  record: Sealed,
  signal: AbortSignal,
): Promise<Working> {
  signal.throwIfAborted();
  const { payload, files, ...meta } = record;
  const body = await unseal(v.key, identity(v, meta), payload);
  signal.throwIfAborted();
  if (meta.kind === "note") return { meta, body, cache: [] };
  const { cache, ...scene } = await unpack(
    v.key,
    context(v, meta),
    body,
    files,
    signal,
  );
  signal.throwIfAborted();
  return { meta, scene, body: "", cache };
}
export async function read(v: Vault, uid: string, signal: AbortSignal) {
  const record = await endpoint(v.ws)<Sealed>(
    { op: "read", folder: v.folder, uid },
    signal,
  );
  if (record.uid !== uid) throw Error();
  return reveal(v, record, signal);
}
export class SecretEditor {
  readonly queue: SecretQueue<Sealed>;
  private readonly pack = sceneCodec(seal, unseal).pack;
  private remote: Set<string>;
  private controller = new AbortController();
  private v: Vault;
  private saved: (m: Meta) => void;
  private ticket = 0;
  current: Working;
  conflict?: Working;
  signature = "";
  constructor(
    v: Vault,
    doc: Working,
    notify: () => void,
    saved: (m: Meta) => void,
  ) {
    this.v = v;
    this.current = doc;
    this.saved = saved;
    this.remote = new Set(doc.cache.map((c) => c.box.id));
    this.queue = new SecretQueue((s) => this.write(s), notify);
  }
  get status(): SaveState {
    if (this.conflict) return "conflict";
    return this.queue.failed ? "failed" : this.queue.dirty ? "saving" : "saved";
  }
  edit(title: string, body: string, scene = this.current.scene) {
    const { meta, cache } = this.current;
    this.current = { meta: { ...meta, title }, body, scene, cache };
    const next = { ...meta, title, revision: meta.revision + 1 };
    const ticket = ++this.ticket;
    this.queue.edit(async () => {
      const packed = scene
        ? await this.pack(this.v.key, context(this.v, next), scene, cache)
        : undefined;
      if (packed && this.ticket === ticket) this.current.cache = packed.cache;
      const payload = await seal(
        this.v.key,
        identity(this.v, next),
        packed?.body ?? body,
      );
      return { ...next, payload, files: packed?.files ?? [] };
    });
  }
  private async write(snapshot: Sealed) {
    const {
      v,
      controller: { signal },
    } = this;
    const { uid, kind, title, files } = snapshot;
    const revision = this.current.meta.revision;
    let payload = snapshot.payload;
    // Another edit may have been sealed while the previous revision was in flight.
    if (snapshot.revision !== revision + 1) {
      const plain = await unseal(v.key, identity(v, snapshot), payload);
      payload = await seal(
        v.key,
        identity(v, { ...snapshot, revision: revision + 1 }),
        plain,
      );
    }
    signal.throwIfAborted();
    try {
      const result = await endpoint(v.ws)<
        Pick<Meta, "id" | "url" | "revision">
      >(
        {
          op: "save",
          folder: v.folder,
          uid,
          kind,
          title,
          revision,
          payload,
          files: files.map((b) => b.id),
          uploads: files.filter((b) => !this.remote.has(b.id)),
        },
        signal,
      );
      signal.throwIfAborted();
      this.remote = new Set(files.map((b) => b.id));
      Object.assign(this.current.meta, result);
      this.saved({ ...this.current.meta, title });
    } catch (e) {
      if (e instanceof RequestError && e.status === 409) {
        const latest = await read(v, uid, signal);
        signal.throwIfAborted();
        this.conflict = latest;
      }
      throw e;
    }
  }
  keep() {
    if (!this.conflict) return;
    const { meta, cache } = this.conflict;
    this.remote = new Set(cache.map((c) => c.box.id));
    this.current.meta = { ...meta, title: this.current.meta.title };
    this.conflict = undefined;
    this.edit(this.current.meta.title, this.current.body);
    void this.queue.flush();
  }
  retain() {
    const draft = this.stop();
    if (draft) return { draft, remote: new Set(this.remote) };
  }
  restore(snapshot: Sealed, remote: Set<string>) {
    this.remote = remote;
    this.queue.failed = true;
    this.queue.edit(async () => snapshot);
  }
  stop() {
    this.controller.abort();
    return this.queue.stop();
  }
}
