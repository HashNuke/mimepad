import { useState } from "react";
import { ChevronRight, FolderClosed, FolderOpen } from "lucide-react";
import { Skeleton } from "./Controls";
import { useText } from "./i18n";
import type { FolderColor } from "./types";
import s from "./FolderTree.module.css";

export type FolderNode = {
  id: string;
  name: string;
  color: FolderColor;
  hasChildren?: boolean;
};
export type Branches = Record<
  string,
  FolderNode[] | "loading" | "error" | undefined
>;
export type FolderTreeProps = {
  roots: FolderNode[];
  branches: Branches;
  initialOpen?: string[];
  selected?: string;
  exclude?: string;
  wrapRow?: (node: FolderNode, row: React.ReactNode) => React.ReactNode;
  onLoad: (id: string) => void;
  onSelect: (id: string) => void;
};
export function FolderTree({
  roots,
  branches,
  selected,
  exclude,
  wrapRow,
  onLoad,
  onSelect,
  initialOpen,
}: FolderTreeProps) {
  const t = useText();
  const [expanded, setExpanded] = useState(() => new Set(initialOpen));
  const visible = (nodes: FolderNode[]) =>
    exclude === undefined ? nodes : nodes.filter((node) => node.id !== exclude);
  const visibleRoots = visible(roots);
  function rows(nodes: FolderNode[], depth: number): React.ReactNode {
    return nodes.map((node) => {
      const { id, name, color, hasChildren } = node;
      const branch = branches[id];
      const children = Array.isArray(branch) ? visible(branch) : branch;
      const expandable =
        hasChildren &&
        !(
          exclude !== undefined &&
          Array.isArray(children) &&
          children.length === 0
        );
      const open = !!expandable && expanded.has(id);
      const Icon = open ? FolderOpen : FolderClosed;
      const row = (
        <div
          className={s.line}
          style={{ paddingInlineStart: Math.min(depth, 4) * 14 }}
          data-current={selected === id}
          data-actions={!!wrapRow}
        >
          {expandable ? (
            <button
              type="button"
              className={"icon " + s.toggle}
              aria-expanded={open}
              aria-label={t(open ? "tree.close" : "tree.open", { name })}
              onClick={() => {
                const next = new Set(expanded);
                if (open) next.delete(id);
                else {
                  next.add(id);
                  if (!children) onLoad(id);
                }
                setExpanded(next);
              }}
            >
              <ChevronRight aria-hidden />
            </button>
          ) : (
            <span className={s.space} />
          )}
          <button
            type="button"
            className={s.label}
            aria-current={selected === id}
            title={name}
            onClick={() => onSelect(id)}
          >
            <Icon aria-hidden data-color={color} />
            <span className="truncate">{name}</span>
          </button>
        </div>
      );
      return (
        <li key={id}>
          {wrapRow ? wrapRow(node, row) : row}
          {open &&
            (children === "error" ? (
              <div className={s.error} role="alert">
                {t("tree.failed")}
                <button type="button" onClick={() => onLoad(id)}>
                  {t("library.retry")}
                </button>
              </div>
            ) : !children || children === "loading" ? (
              <div className={s.pending}>
                <Skeleton label={t("tree.loading", { name })} />
              </div>
            ) : children.length ? (
              <ul>{rows(children, depth + 1)}</ul>
            ) : (
              <div role="status" className={s.pending}>
                {t("tree.empty")}
              </div>
            ))}
        </li>
      );
    });
  }
  return visibleRoots.length ? (
    <ul className={s.tree}>{rows(visibleRoots, 0)}</ul>
  ) : (
    <div role="status" className={s.pending}>
      {t("tree.none")}
    </div>
  );
}
