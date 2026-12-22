export type Kind = "note" | "drawing";
export type DocumentItem = {
  sourceLink?: string;
  url?: string;
  id: number;
  kind: Kind;
  title: string;
  folder: string;
  snippet: string;
  searchText?: string;
  date: string;
  modified?: string;
  group: string;
  starred?: boolean;
  autoTitle?: boolean;
};
export type Scope =
  | { folder: string }
  | { collection: "All documents" | "Notes" | "Drawings" | "Favorites" };
export type SaveState =
  "saved" | "editing" | "saving" | "failed" | "conflict" | "readonly";
export const keyOf = (item: Pick<DocumentItem, "kind" | "id">) =>
  item.kind + "-" + item.id;
export const folderColors = [
  "violet",
  "orange",
  "teal",
  "blue",
  "rose",
  "slate",
] as const;
export type FolderColor = (typeof folderColors)[number];
export type TrashEntry = {
  path?: string[];
  originalFolderId?: string;
  destination?: string[];
  daysRemaining: number;
  id: string;
  folder: string;
  color: FolderColor;
} & (
  | { kind: "folder"; documents: DocumentItem[] }
  | { kind: "document"; documents: [DocumentItem] }
);
export type LibraryActions = {
  restore: (entry: TrashEntry) => void;
  purge: (entry: TrashEntry) => void;
  renameDocument: (doc: DocumentItem, title: string) => void;
  moveDocument: (doc: DocumentItem, folder: string) => void;
  duplicateDocument: (doc: DocumentItem) => void;
  deleteDocument: (doc: DocumentItem) => void;
  renameFolder: (folder: string, name: string) => void;
  changeColor: (folder: string, color: FolderColor) => void;
  deleteFolder: (folder: string) => void;
};
export type LibraryProps = {
  pagination?: {
    state: "more" | "loading" | "error" | "end";
    next: () => void;
    resetKey: string;
    onSort?: (title: boolean) => void;
  };
  onAccountOpen?: () => void;
  release?: {
    current: string;
    available?: { version: string; changelog: string };
  };
  trash: TrashEntry[];
  folders: string[];
  colors: ReadonlyMap<string, FolderColor>;
  actions?: LibraryActions;
  documents: DocumentItem[];
  scope: Scope;
  selected?: DocumentItem;
  query: string;
  onSearch: (query: string) => void;
  onScope: (scope: Scope) => void;
  onSelect: (doc: DocumentItem) => void;
  onCreate: (kind: Kind | "folder", name: string, folder?: string) => void;
  onStar: (doc: DocumentItem) => void;
  onSettings: () => void;
  onSignOut: () => void;
  username: string;
  status?: "loading" | "error" | "refreshing";
  onRetry: () => void;
};
