import { unseal } from "./secretBox.ts";
export type Meta = {
  id: number;
  uid: string;
  kind: "note" | "drawing";
  title: string;
  revision: number;
  url: string;
  days?: number;
  excerpt?: string;
};
export type Page = {
  documents: Meta[];
  generation: number;
  total?: number;
  cursor?: string;
};
export type Vault = { ws: string; folder: string; key: CryptoKey };
export function context(v: Vault, m: Meta) {
  return [v.ws, v.folder, m.kind, m.uid];
}
export function identity(v: Vault, m: Meta) {
  return [...context(v, m), m.revision, m.title];
}
export type ScanPage = {
  v: Vault;
  query: string;
  docs: (Meta & { payload?: string })[];
};
export async function scan({ v, query, docs }: ScanPage) {
  const matches: Meta[] = [];
  const term = query.toLowerCase();
  for (const { payload, ...m } of docs) {
    const body =
      m.kind === "note" ? await unseal(v.key, identity(v, m), payload!) : "";
    const start = body.toLowerCase().indexOf(term);
    if (start >= 0 || m.title.toLowerCase().includes(term))
      matches.push({
        ...m,
        excerpt:
          start < 0
            ? undefined
            : body.slice(Math.max(0, start - 24), start + 90),
      });
  }
  return matches;
}
