const utf8 = new TextEncoder();
export const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));
export function encode(bytes: Uint8Array) {
  let raw = "";
  for (let i = 0; i < bytes.length; i += 16384)
    raw += String.fromCharCode(...bytes.subarray(i, i + 16384));
  return btoa(raw);
}
export function decode(value: string) {
  // Mapping a string iterator with Uint8Array.from builds a large temporary array.
  const raw = atob(value);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}
export async function root(bytes: Uint8Array) {
  try {
    return await crypto.subtle.importKey(
      "raw",
      new Uint8Array(bytes),
      "HKDF",
      false,
      ["deriveKey"],
    );
  } finally {
    bytes.fill(0);
  }
}
type Context = (string | number)[];
async function parameters(
  root: CryptoKey,
  context: Context,
  header: Uint8Array<ArrayBuffer>,
) {
  const info = utf8.encode(JSON.stringify(["mimepad", 1, ...context]));
  const key = await crypto.subtle.deriveKey(
    { name: "HKDF", salt: header.subarray(0, 32), info, hash: "SHA-256" },
    root,
    { name: "AES-GCM", length: 256 },
    false,
    ["encrypt", "decrypt"],
  );
  return {
    key,
    algorithm: {
      name: "AES-GCM",
      iv: header.subarray(32, 44),
      additionalData: info,
      tagLength: 128,
    },
  };
}
export async function seal(
  root: CryptoKey,
  context: Context,
  value: string | Uint8Array<ArrayBuffer>,
) {
  const header = random(44);
  const { key, algorithm } = await parameters(root, context, header);
  const ciphertext = await crypto.subtle.encrypt(
    algorithm,
    key,
    typeof value === "string" ? utf8.encode(value) : value,
  );
  const out = new Uint8Array(44 + ciphertext.byteLength);
  out.set(header);
  out.set(new Uint8Array(ciphertext), 44);
  return encode(out);
}
export async function openBytes(
  root: CryptoKey,
  context: Context,
  box: string,
) {
  const bytes = decode(box);
  if (bytes.length < 60) throw Error();
  const { key, algorithm } = await parameters(root, context, bytes);
  return new Uint8Array(
    await crypto.subtle.decrypt(algorithm, key, bytes.subarray(44)),
  );
}
export async function unseal(root: CryptoKey, context: Context, box: string) {
  const raw = await openBytes(root, context, box);
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(
      raw,
    );
  } finally {
    raw.fill(0);
  }
}
export class KeyLifetime {
  private idle: number;
  private hidden: number;
  private deadline: number;
  private background = Infinity;
  constructor(idle: number, hidden: number, now: number) {
    this.idle = idle * 60000;
    this.hidden = hidden * 60000;
    this.deadline = now + this.idle;
  }
  remaining(now: number) {
    return Math.min(this.deadline, this.background) - now;
  }
  touch(now: number) {
    if (this.remaining(now) <= 0 || this.background !== Infinity) return false;
    this.deadline = now + this.idle;
    return true;
  }
  hide(now: number) {
    this.background = Math.min(this.background, now + this.hidden);
  }
  resume(now: number) {
    if (this.remaining(now) <= 0) return false;
    this.background = Infinity;
    return true;
  }
}
