export type Kind = "note" | "drawing";
export type DocumentItem = {
  id: number;
  kind: Kind;
  title: string;
  folder: string;
  snippet: string;
  searchText?: string;
  date: string;
  group: string;
  starred?: boolean;
  autoTitle?: boolean;
};
export type Scope =
  | { folder: string }
  | { collection: "All documents" | "Notes" | "Drawings" | "Favorites" };
export type SaveState =
  "saved" | "editing" | "saving" | "failed" | "conflict" | "readonly";
export const keyOf = (item: DocumentItem) => item.kind + "-" + item.id;
export type LibraryProps = {
  folders: string[];
  documents: DocumentItem[];
  scope: Scope;
  selected?: DocumentItem;
  query: string;
  onSearch: (query: string) => void;
  onScope: (scope: Scope) => void;
  onRename?: (title: string) => void;
  onSelect: (doc: DocumentItem) => void;
  onCreate: (kind: Kind | "folder", name: string, folder?: string) => void;
  onStar: (doc: DocumentItem) => void;
  onSettings: () => void;
  onSignOut: () => void;
  username: string;
  status?: "loading" | "error" | "refreshing";
  onRetry: () => void;
};
