import type { SaveState } from "./types";

type Save = (content: string, revision: number) => Promise<number>;

// A draft belongs to one document. Switching panes never reassigns its writes.
export class Draft {
  content: string;
  revision: number;
  state: SaveState = "saved";
  private saved: string;
  private save: Save;
  private notify: () => void;
  private timer?: ReturnType<typeof setTimeout>;
  private writing?: Promise<boolean>;

  constructor(
    content: string,
    revision: number,
    save: Save,
    notify: () => void,
  ) {
    this.content = this.saved = content;
    this.revision = revision;
    this.save = save;
    this.notify = notify;
  }
  private disposed = false;
  dispose() {
    this.disposed = true;
    clearTimeout(this.timer);
    this.notify = () => {};
  }
  edit(content: string) {
    if (this.disposed) return;
    if (this.content === content) return;
    this.content = content;
    if (this.state !== "conflict" && this.state !== "failed") {
      this.state = "editing";
      clearTimeout(this.timer);
      this.timer = setTimeout(() => void this.flush(), 500);
    }
    this.notify();
  }
  resolve(latest: string, revision: number, keep = true) {
    this.revision = revision;
    this.saved = latest;
    if (!keep) this.content = latest;
    this.state = this.content === latest ? "saved" : "editing";
    this.notify();
  }
  flush(): Promise<boolean> {
    clearTimeout(this.timer);
    if (this.writing) return this.writing;
    if (this.state === "conflict") return Promise.resolve(false);
    this.writing = this.drain().finally(() => {
      this.writing = undefined;
    });
    return this.writing;
  }
  private async drain() {
    try {
      while (this.content !== this.saved) {
        if (this.disposed) return false;
        const content = this.content;
        this.state = "saving";
        this.notify();
        this.revision = await this.save(content, this.revision);
        this.saved = content;
      }
      this.state = "saved";
      this.notify();
      return true;
    } catch (error) {
      this.state =
        (error as { status?: number })?.status === 409 ? "conflict" : "failed";
      this.notify();
      return false;
    }
  }
}
