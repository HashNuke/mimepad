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
