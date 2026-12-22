// Seal each edit immediately. Only the newest sealed snapshot may be sent.
// stop() detaches pending encryption from network work on forced lock.
export class SecretQueue<T> {
  private pending?: Promise<T | undefined>;
  private timer?: ReturnType<typeof setTimeout>;
  private running?: Promise<boolean>;
  private stopped = false;
  private write: (snapshot: T) => Promise<void>;
  private notify: () => void;
  failed = false;
  unsafe = false;
  constructor(write: (snapshot: T) => Promise<void>, notify: () => void) {
    this.write = write;
    this.notify = notify;
  }
  get dirty() {
    return !!this.pending;
  }
  edit(seal: () => Promise<T>) {
    if (this.stopped) return;
    clearTimeout(this.timer);
    const current = seal().catch(() => undefined);
    this.pending = current;
    void current.then((value) => {
      if (this.pending !== current || this.stopped) return;
      this.unsafe = value === undefined;
      this.notify();
    });
    if (!this.failed) this.timer = setTimeout(() => void this.flush(), 500);
    this.notify();
  }
  flush() {
    clearTimeout(this.timer);
    if (this.running) return this.running;
    if (!this.pending) return Promise.resolve(true);
    this.failed = false;
    this.running = this.drain().finally(() => {
      this.running = undefined;
      if (!this.stopped) this.notify();
    });
    return this.running;
  }
  private async drain() {
    try {
      while (this.pending && !this.stopped) {
        const snapshot = this.pending;
        const value = await snapshot;
        if (this.stopped) return false;
        if (snapshot !== this.pending) continue;
        if (value === undefined) throw Error();
        await this.write(value);
        if (snapshot === this.pending) this.pending = undefined;
      }
      return !this.stopped;
    } catch {
      this.failed = true;
      return false;
    }
  }
  stop() {
    this.stopped = true;
    clearTimeout(this.timer);
    return this.pending;
  }
}
