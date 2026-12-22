import { flushSync } from "react-dom";
import {
  endpoint,
  derive,
  searchFolder,
  type Link,
  type Folder,
  type Progress,
} from "./secretClient";
import {
  SecretEditor,
  read,
  reveal,
  type Working,
  type Sealed,
} from "./secretEditor";
import type { Vault, Meta, Page } from "./secretRecords";
import type { LockState, PageState } from "./SecretAccess";
import { KeyLifetime } from "./secretBox";
import type { TrashEntry } from "./types";

type Timers = { idle: number; hidden: number };
type Prompt = {
  create?: Meta["kind"];
  uid?: string;
  title?: string;
  kind?: string;
};
export type HeldDrafts = Map<
  string,
  Map<string, { draft: Promise<Sealed | undefined>; remote: Set<string> }>
>;
type Options = {
  held: HeldDrafts;
  ws: string;
  timers: Timers;
  base: string;
  notify: () => void;
  error: () => void;
  ordinary: () => Promise<boolean>;
  enter: () => void;
};
export class SecretSession {
  private options: Options;
  private post: ReturnType<typeof endpoint>;
  private gate = new AbortController();
  private auth = new AbortController();
  private scanner?: AbortController;
  private searchTimer?: number;
  private alarm?: number;
  private lifetime?: KeyLifetime;
  private vault?: Vault;
  private held: HeldDrafts;
  private reading?: AbortController;
  private trashGeneration = 0;
  private target?: Prompt;
  private active = false;
  private cursor?: string;
  private pageTicket = 0;
  private action = false;
  trashState?: "loading" | "error";
  deleting = false;
  private version = 0;
  folders: Folder[] = [];
  folder?: Folder;
  docs: Meta[] = [];
  deleted: TrashEntry[] = [];
  paging: PageState = "end";
  editor?: SecretEditor;
  lockState: LockState = "locked";
  prompt?: Prompt;
  dialog?: "remove";
  submit: "ready" | "pending" | "error" = "ready";
  token?: string;
  status?: "body" | "files" | "error" | "fileError";
  query = "";
  progress?: Progress;
  results: Meta[] = [];
  list?: () => void;
  page?: () => void;
  leaving?: (choice: "discard" | "retry" | "cancel") => void;
  get unlocked() {
    return !!this.vault;
  }
  get timers() {
    return this.options.timers;
  }
  get key() {
    return this.version;
  }
  constructor(options: Options) {
    this.options = options;
    this.held = options.held;
    this.post = endpoint(options.ws);
  }
  private update = () => {
    if (this.active) this.options.notify();
  };
  private error = () => {
    if (this.active) this.options.error();
  };
  start(link?: Link) {
    this.active = true;
    const signal = this.gate.signal;
    void this.post<{ folders: Folder[] }>({ op: "folders" }, signal)
      .then(({ folders }) => {
        if (signal.aborted) return;
        this.folders = folders;
        if (link) {
          const found = folders.find((f) => f.folder === link.folder);
          if (found) {
            this.choose(found);
            this.prompt = link;
          } else this.error();
        }
        this.update();
      })
      .catch(() => {
        if (!signal.aborted) this.error();
      });
    const events = [
      "keydown",
      "pointerdown",
      "wheel",
      "input",
      "touchmove",
      "scroll",
    ] as const;
    const activity = (e: Event) => {
      if (
        !this.lifetime ||
        !e.isTrusted ||
        !(e.target instanceof Element) ||
        !e.target.closest("[data-secret],dialog")
      )
        return;
      if (!this.lifetime.touch(Date.now()) && !document.hidden) this.lock();
    };
    const visibility = () => {
      if (!this.lifetime) return;
      const now = Date.now();
      if (document.hidden) {
        document.documentElement.setAttribute("data-conceal-secrets", "");
        this.lifetime.hide(now);
        this.schedule();
      } else {
        if (!this.lifetime.resume(now)) flushSync(() => this.lock(true));
        else this.schedule();
        document.documentElement.removeAttribute("data-conceal-secrets");
      }
    };
    const exit = () => flushSync(() => this.lock());
    const protect = (e: BeforeUnloadEvent) => {
      if (this.editor?.queue.dirty || this.held.size) e.preventDefault();
    };
    for (const event of events)
      document.addEventListener(event, activity, true);
    document.addEventListener("visibilitychange", visibility);
    document.addEventListener("resume", visibility);
    window.addEventListener("focus", visibility);
    window.addEventListener("pageshow", visibility);
    window.addEventListener("pagehide", exit);
    window.addEventListener("mimepad-expired", exit);
    window.addEventListener("beforeunload", protect);
    return () => {
      this.active = false;
      this.lock();
      for (const event of events)
        document.removeEventListener(event, activity, true);
      document.removeEventListener("visibilitychange", visibility);
      document.removeEventListener("resume", visibility);
      window.removeEventListener("focus", visibility);
      window.removeEventListener("pageshow", visibility);
      window.removeEventListener("pagehide", exit);
      window.removeEventListener("mimepad-expired", exit);
      window.removeEventListener("beforeunload", protect);
    };
  }
  private schedule() {
    clearTimeout(this.alarm);
    if (!this.lifetime) return;
    const left = this.lifetime.remaining(Date.now());
    if (left <= 0) return flushSync(() => this.lock(true));
    this.alarm = window.setTimeout(
      () => this.schedule(),
      Math.min(left, 2147483647),
    );
  }
  private grant(key: CryptoKey) {
    if (document.hidden || !this.folder) return;
    this.vault = { key, folder: this.folder.folder, ws: this.options.ws };
    this.lifetime = new KeyLifetime(
      this.timers.idle,
      this.timers.hidden,
      Date.now(),
    );
    this.schedule();
    this.prompt = undefined;
    this.lockState = "locked";
    this.update();
  }
  private resetEditor() {
    this.reading?.abort();
    this.reading = undefined;
    this.editor?.stop();
    this.editor = undefined;
    this.status = undefined;
    this.target = undefined;
    this.version++;
  }
  lock(expired = false) {
    const pending = this.editor?.retain();
    if (this.folder && pending) {
      const drafts = this.held.get(this.folder.folder) ?? new Map();
      drafts.set(this.editor!.current.meta.uid, pending);
      const folder = this.folder.folder,
        uid = this.editor!.current.meta.uid;
      this.held.set(folder, drafts);
      void pending.draft.then((record) => {
        if (record || drafts.get(uid) !== pending) return;
        drafts.delete(uid);
        if (!drafts.size && this.held.get(folder) === drafts)
          this.held.delete(folder);
        if (this.folder?.folder === folder && !this.unlocked && !drafts.size) {
          this.lockState = "locked";
          this.update();
        }
      });
    }
    this.resetEditor();
    this.gate.abort();
    this.gate = new AbortController();
    this.close();
    this.cancelSearch();
    this.vault = undefined;
    this.lifetime = undefined;
    clearTimeout(this.alarm);
    this.leaving?.("cancel");
    this.deleted = [];
    this.action = false;
    this.deleting = false;
    this.trashState = undefined;
    this.lockState =
      this.folder && this.held.has(this.folder.folder)
        ? "draft"
        : expired
          ? "relocked"
          : "locked";
    if (this.paging === "loading") this.paging = "error";
    if (this.active && this.folder) this.list?.();
    this.update();
    document.documentElement.removeAttribute("data-conceal-secrets");
  }
  async flush(): Promise<boolean> {
    const editor = this.editor;
    if (!editor) return true;
    if (!editor.conflict && (await editor.queue.flush()))
      return editor === this.editor;
    if (editor !== this.editor || this.leaving) return false;
    return new Promise((resolve) => {
      this.leaving = (choice) => {
        this.leaving = undefined;
        this.update();
        if (choice === "discard") {
          this.resetEditor();
          this.update();
          resolve(true);
        } else if (choice === "retry" && !editor.conflict)
          resolve(editor.queue.flush());
        else resolve(false);
      };
      this.update();
    });
  }
  async leave(next: () => void) {
    if (!(await this.flush())) return;
    this.lock();
    this.folder = undefined;
    this.docs = [];
    history.replaceState(null, "", this.options.base);
    this.update();
    next();
  }
  async selectFolder(f: Folder, show: () => void, remove = false) {
    if (this.folder === f && !remove) {
      show();
      return;
    }
    if (
      !(await this.options.ordinary()) ||
      !(await this.flush()) ||
      !this.active
    )
      return;
    this.choose(f);
    history.replaceState(null, "", this.options.base);
    if (remove) this.dialog = "remove";
    this.update();
    show();
  }
  private choose(f: Folder) {
    this.lock();
    this.options.enter();
    this.folder = f;
    this.lockState = this.held.has(f.folder) ? "draft" : "locked";
    this.docs = [];
    this.cursor = undefined;
    this.paging = "more";
    void this.more();
  }
  more = async () => {
    if (!this.folder || this.paging === "loading" || this.paging === "end")
      return;
    const ticket = ++this.pageTicket,
      signal = this.gate.signal;
    this.paging = "loading";
    this.update();
    try {
      const page = await this.post<Page>(
        { op: "page", folder: this.folder.folder, cursor: this.cursor },
        signal,
      );
      if (signal.aborted || ticket !== this.pageTicket) return;
      const ids = new Set(this.docs.map((d) => d.uid));
      this.docs = [
        ...this.docs,
        ...page.documents.filter((d) => !ids.has(d.uid)),
      ];
      this.cursor = page.cursor;
      this.paging = this.cursor ? "more" : "end";
    } catch {
      if (!signal.aborted && ticket === this.pageTicket) this.paging = "error";
    }
    this.update();
  };
  close() {
    this.auth.abort();
    this.auth = new AbortController();
    this.dialog = undefined;
    this.prompt = undefined;
    this.token = undefined;
    this.submit = "ready";
    if (this.lockState === "unlocking" || this.lockState === "wrong")
      this.lockState = "locked";
    this.update();
  }
  ask(id?: number) {
    this.prompt = this.docs.find((d) => d.id === id) ?? {};
    this.update();
  }
  createDocument(kind: Meta["kind"], show: () => void) {
    if (!this.folder) return;
    if (!this.unlocked) {
      this.prompt = { create: kind };
      this.update();
      return;
    }
    void this.add(kind, show);
  }
  async createFolder(name: string, password: string, cancel: AbortSignal) {
    const signal = AbortSignal.any([cancel, this.auth.signal]);
    if (!(await this.options.ordinary())) throw Error();
    const folder = crypto.randomUUID();
    const { key, salt, wrapped } = await derive(
      { ws: this.options.ws, folder },
      password,
      signal,
    );
    signal.throwIfAborted();
    const { number } = await this.post<{ number: number }>(
      { op: "createFolder", folder, name, salt, wrapped },
      signal,
    );
    signal.throwIfAborted();
    const row = { number, folder, name, salt, wrapped, version: 1 };
    this.folders = [...this.folders, row];
    this.choose(row);
    history.replaceState(null, "", this.options.base);
    this.grant(key);
  }
  async submitForm(password: string) {
    if (this.submit === "pending") return;
    const signal = this.auth.signal;
    this.submit = "pending";
    this.update();
    try {
      if (this.folder) {
        const { folder, name } = this.folder;
        if (!this.token) {
          const { token } = await this.post<{ token: string }>(
            { op: "verify", folder, password },
            signal,
          );
          signal.throwIfAborted();
          this.token = token;
          this.submit = "ready";
        } else {
          await this.post(
            { op: "remove", folder, confirmation: name, token: this.token },
            signal,
          );
          signal.throwIfAborted();
          this.held.delete(folder);
          this.folders = this.folders.filter((f) => f.folder !== folder);
          await this.leave(() => {});
        }
      }
    } catch {
      if (!signal.aborted) {
        this.submit = "error";
        this.token = undefined;
      }
    }
    this.update();
  }
  async unlock(password: string) {
    if (!this.folder || this.lockState === "unlocking") return;
    const { folder, version, salt, wrapped } = this.folder,
      signal = this.auth.signal,
      target = this.prompt;
    this.lockState = "unlocking";
    this.update();
    try {
      if (version !== 1 || !salt || !wrapped) throw Error();
      const { key } = await derive(
        { ws: this.options.ws, folder, salt, wrapped },
        password,
        signal,
      );
      signal.throwIfAborted();
      if (document.hidden) {
        this.close();
        return;
      }
      this.grant(key);
      if (target?.create) {
        void this.add(target.create, this.page);
        return;
      }
      const uid = target?.uid ?? this.held.get(folder)?.keys().next().value;
      if (uid) {
        this.page?.();
        void this.open({ ...target, uid });
      }
    } catch {
      if (!signal.aborted) {
        this.lockState = "wrong";
        this.update();
      }
    }
  }
  private show(doc: Working) {
    this.resetEditor();
    const editor: SecretEditor = new SecretEditor(
      this.vault!,
      doc,
      this.update,
      (m) => {
        if (this.editor !== editor) return;
        this.docs = [m, ...this.docs.filter((d) => d.uid !== m.uid)];
        history.replaceState(null, "", m.url);
        this.update();
      },
    );
    this.editor = editor;
    if (doc.meta.url) history.replaceState(null, "", doc.meta.url);
    this.update();
  }
  async add(kind: Meta["kind"], show?: () => void) {
    const v = this.vault;
    if (!v || !(await this.flush()) || v !== this.vault) return;
    this.cancelSearch();
    this.show({
      meta: {
        uid: crypto.randomUUID(),
        id: 0,
        kind,
        title: "",
        revision: 0,
        url: "",
      },
      body: "",
      cache: [],
      scene: kind === "drawing" ? { elements: [], files: {} } : undefined,
    });
    this.editor!.edit("", "");
    show?.();
  }
  async open(target: Prompt) {
    const v = this.vault;
    if (!v || !target.uid || !(await this.flush()) || v !== this.vault) return;
    this.resetEditor();
    this.reading = new AbortController();
    const { signal } = this.reading;
    this.target = target;
    this.status = target.kind === "drawing" ? "files" : "body";
    this.update();
    try {
      const drafts = this.held.get(v.folder);
      const pending = drafts?.get(target.uid);
      if (pending) {
        const record = await pending.draft;
        if (!record) throw Error();
        const working = await reveal(v, record, signal);
        signal.throwIfAborted();
        working.meta.revision--;
        this.show(working);
        this.editor!.restore(record, pending.remote);
        drafts!.delete(target.uid);
        if (!drafts!.size) this.held.delete(v.folder);
        return;
      }
      const doc = await read(v, target.uid, signal);
      if (!signal.aborted) this.show(doc);
    } catch {
      if (!signal.aborted) {
        this.status = target.kind === "drawing" ? "fileError" : "error";
        this.update();
      }
    }
  }
  select(id: number) {
    const item = (this.progress ? this.results : this.docs).find(
      (m) => m.id === id,
    );
    if (item) void this.open(item);
  }
  retry() {
    if (this.target) void this.open(this.target);
    else void this.editor?.queue.flush();
  }
  reload() {
    if (this.editor?.conflict) this.show(this.editor.conflict);
  }
  cancelSearch(partial = false) {
    clearTimeout(this.searchTimer);
    this.scanner?.abort();
    if (partial && this.progress)
      this.progress = { ...this.progress, state: "cancelled" };
    else {
      this.progress = undefined;
      this.query = "";
      this.results = [];
    }
    this.update();
  }
  search(query: string) {
    this.cancelSearch();
    this.query = query;
    const v = this.vault;
    if (!v || !query.trim()) return;
    this.progress = { state: "scanning", done: 0, total: 1 };
    this.scanner = new AbortController();
    const signal = this.scanner.signal;
    this.searchTimer = window.setTimeout(
      () =>
        void searchFolder(
          v,
          query.trim(),
          signal,
          () => this.lock(),
          (progress, hits) => {
            this.progress = progress;
            this.results = hits;
            this.update();
          },
        ),
      220,
    );
  }
  async trash(op: "list" | "trash" | "restore" | "purge", entry?: TrashEntry) {
    const v = this.vault;
    if (!v || this.action) return;
    this.action = true;
    this.trashState = "loading";
    this.update();
    const signal = this.gate.signal;
    try {
      if (op === "trash") {
        const editor = this.editor;
        if (!editor || !(await this.flush()) || this.editor !== editor) return;
        const { uid, revision } = editor.current.meta;
        this.deleting = true;
        this.update();
        await this.post({ op, folder: v.folder, uid, revision }, signal);
        signal.throwIfAborted();
        if (editor === this.editor) {
          this.resetEditor();
          history.replaceState(null, "", this.options.base);
        }
        this.deleting = false;
        this.cancelSearch();
        this.docs = this.docs.filter((d) => d.uid !== uid);
      } else if (entry) {
        await this.post(
          {
            op,
            folder: v.folder,
            uid: entry.id,
            generation: this.trashGeneration,
          },
          signal,
        );
        signal.throwIfAborted();
        this.cancelSearch();
        if (op === "restore") {
          this.cursor = undefined;
          this.docs = [];
          this.paging = "more";
          void this.more();
          this.page?.();
          void this.open({ uid: entry.id, kind: entry.documents[0].kind });
        }
      }
      let cursor: string | undefined, generation: number | undefined;
      const deleted: TrashEntry[] = [];
      do {
        const page: Page = await this.post<Page>(
          { op: "page", folder: v.folder, trash: true, cursor },
          signal,
        );
        signal.throwIfAborted();
        generation ??= page.generation;
        if (generation !== page.generation) throw Error();
        const folder = this.folder!.name;
        for (const m of page.documents)
          deleted.push({
            kind: "document",
            id: m.uid,
            folder,
            color: "violet",
            daysRemaining: m.days!,
            documents: [
              {
                id: m.id,
                kind: m.kind,
                title: m.title,
                folder,
                snippet: "",
                group: "",
                date: "",
              },
            ],
          });
        cursor = page.cursor;
      } while (cursor);
      this.trashGeneration = generation;
      this.deleted = deleted;
    } catch {
      if (!signal.aborted) {
        this.deleted = [];
        this.trashState = "error";
      }
    } finally {
      if (!signal.aborted) {
        this.action = false;
        this.deleting = false;
        if (this.trashState === "loading") this.trashState = undefined;
        this.update();
      }
    }
  }
}
