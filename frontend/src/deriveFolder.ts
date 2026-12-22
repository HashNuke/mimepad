import { argon2id } from "hash-wasm";
import { root, decode, encode, random, openBytes, seal } from "./secretBox.ts";
type Folder = { ws: string; folder: string; salt?: string; wrapped?: string };
export async function deriveFolder(
  { ws, folder, salt, wrapped }: Folder,
  passphrase: string,
) {
  if ((salt === undefined) !== (wrapped === undefined)) throw Error();
  const bytes = salt === undefined ? random(16) : decode(salt);
  if (
    bytes.length !== 16 ||
    (wrapped !== undefined && decode(wrapped).length !== 92)
  )
    throw Error();
  const password = new TextEncoder().encode(passphrase);
  try {
    const wrapping = await root(
      await argon2id({
        password,
        salt: bytes,
        parallelism: 1,
        iterations: 3,
        memorySize: 65536,
        hashLength: 32,
        outputType: "binary",
      }),
    );
    const context = [ws, folder, "folder"];
    const material =
      wrapped === undefined
        ? random(32)
        : await openBytes(wrapping, context, wrapped);
    const envelope = wrapped ?? (await seal(wrapping, context, material));
    return {
      key: await root(material),
      salt: encode(bytes),
      wrapped: envelope,
    };
  } finally {
    password.fill(0);
  }
}
