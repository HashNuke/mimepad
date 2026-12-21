import type { FolderNode, Branches } from "./FolderTree";
import { folders, docs } from "./fixtures";
import { folderColors } from "./types";
export const roots: FolderNode[] = folders.map((name, i) => ({
  name,
  id: name,
  color: folderColors[i],
  hasChildren: i === 0,
}));
export const loaded: Branches = {
  Engineering: [
    {
      id: "Engineering/Mobile",
      name: "Mobile",
      hasChildren: true,
      color: "blue",
    },
    { id: "Engineering/Web", name: "Web", color: "teal" },
    {
      id: "Engineering/Infrastructure and release operations",
      name: "Infrastructure and release operations",
      color: "orange",
    },
  ],
  "Engineering/Mobile": [
    { id: "Engineering/Mobile/Sync", name: "Sync", color: "violet" },
  ],
};
const paths = [
  "Engineering/Mobile/Sync",
  "Engineering/Mobile",
  "Engineering",
  "Engineering/Web",
];
export const nestedDocs = docs.map((d, i) => ({
  ...d,
  folder: paths[i] ?? d.folder,
}));

const sync = "Engineering/Mobile/Sync";
const offline = sync + "/Offline mode";
export const deepFolder = offline + "/Protocols";
export const deepBranches: Branches = {
  ...loaded,
  "Engineering/Mobile": [
    { id: sync, name: "Sync", color: "violet", hasChildren: true },
  ],
  [sync]: [
    { id: offline, name: "Offline mode", color: "teal", hasChildren: true },
  ],
  [offline]: [{ id: deepFolder, name: "Protocols", color: "orange" }],
};
export const deepDocs = nestedDocs.map((doc, i) =>
  i === 0 ? { ...doc, folder: deepFolder } : doc,
);

export function allFolders(deep: boolean) {
  return [
    ...roots,
    ...Object.values(deep ? deepBranches : loaded).flatMap((rows) =>
      Array.isArray(rows) ? rows : [],
    ),
  ];
}
export const parentOf = (id: string) =>
  id.split("/").slice(0, -1).join("/") || null;
export function childNodes(
  groups: string[],
  colors: Map<string, FolderNode["color"]>,
  parent: string | null,
): FolderNode[] {
  return groups
    .filter((id) => parentOf(id) === parent)
    .map((id) => ({
      id,
      name: id.split("/").at(-1)!,
      color: colors.get(id) ?? "slate",
      hasChildren: groups.some((g) => parentOf(g) === id),
    }));
}
