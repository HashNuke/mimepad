import { useEffect, useRef, useState } from "react";
import type { FolderRow, Notebook, Summary } from "./api";
import type { Branches, FolderNode } from "./FolderTree";

const node = (row: FolderRow): FolderNode => ({
  id: row.name,
  name: row.label,
  color: row.color,
  hasChildren: row.hasChildren,
});

export function useFolderTree(
  api: Notebook,
  scopeKey: string,
  roots: FolderRow[],
  documents: Summary[],
  selected?: Summary,
) {
  const rootIds = JSON.stringify(roots.map((row) => [row.name, row.identity]));
  const hint = useRef<{ id: string; path: string[] } | null>(null);
  const [branches, setBranches] = useState<Branches>({});
  const pending = useRef(new Map<string, AbortController>()).current;
  const [generation, reset] = useState(0);
  function abort() {
    for (const controller of pending.values()) controller.abort();
    pending.clear();
  }
  function invalidate() {
    abort();
    setBranches({});
    reset((v) => v + 1);
  }
  useEffect(() => {
    hint.current = null;
    invalidate();
    return abort;
  }, [scopeKey, api]);
  useEffect(() => {
    invalidate();
  }, [rootIds]);
  async function onLoad(parent: string) {
    if (pending.has(parent)) return;
    const controller = new AbortController();
    pending.set(parent, controller);
    function save(value: Branches[string]) {
      if (!controller.signal.aborted)
        setBranches((previous) => ({ ...previous, [parent]: value }));
    }
    save("loading");
    try {
      const children = await api.children(parent, controller.signal);
      save(children.map(node));
    } catch {
      save("error");
    } finally {
      if (pending.get(parent) === controller) pending.delete(parent);
    }
  }
  const parents = new Map<string, string>();
  const labels = new Map(roots.map((row) => [row.name, row.label]));
  for (const [parent, children] of Object.entries(branches)) {
    if (Array.isArray(children))
      for (const child of children) {
        parents.set(child.id, parent);
        labels.set(child.id, child.name);
      }
  }
  const paths = new Map(documents.map((doc) => [doc.folder, doc.path]));
  if (selected?.path?.length && !paths.has(selected.folder))
    paths.set(selected.folder, selected.path);
  function path(id: string) {
    const currentPath = paths.get(id);
    if (currentPath?.length) return currentPath;
    const trail: string[] = [];
    const seen = new Set<string>();
    for (
      let current: string | undefined = id;
      current && !seen.has(current);
      current = parents.get(current)
    ) {
      seen.add(current);
      const label = labels.get(current);
      if (!label) return hint.current?.id === id ? hint.current.path : [id];
      trail.unshift(label);
    }
    return trail;
  }
  async function reload(affected: (string | null)[], removed: string | null) {
    if (removed) {
      invalidate();
      return;
    }
    const loaded = new Set(affected);
    // Refresh the disclosure hint on a parent that gained or lost its first child.
    for (const id of affected)
      if (id && parents.has(id)) loaded.add(parents.get(id)!);
    await Promise.all(
      [...loaded].map(async (id) => {
        if (!id || !Object.hasOwn(branches, id)) return;
        pending.get(id)?.abort();
        pending.delete(id);
        await onLoad(id);
      }),
    );
  }
  return {
    reload,
    remember(id: string, path: string[]) {
      hint.current = { id, path };
    },
    roots: roots.map(node),
    branches: Object.assign(Object.create(null) as Branches, branches),
    onLoad,
    path,
    generation,
    invalidate,
    parentOf: (id: string) => parents.get(id) ?? null,
  };
}
