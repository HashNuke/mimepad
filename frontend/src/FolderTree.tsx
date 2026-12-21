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
  onLoad: (id: string) => void;
  onSelect: (id: string) => void;
};
export function FolderTree({
  roots,
  branches,
  selected,
  onLoad,
  onSelect,
  initialOpen,
}: FolderTreeProps) {
  const t = useText();
  const [expanded, setExpanded] = useState(() => new Set(initialOpen));
  function rows(nodes: FolderNode[], depth: number): React.ReactNode {
    return nodes.map(({ id, name, color, hasChildren }) => {
      const children = branches[id];
      const open = !!hasChildren && expanded.has(id);
      const Icon = open ? FolderOpen : FolderClosed;
      return (
        <li key={id}>
          <div
            className={s.line}
            style={{ paddingInlineStart: Math.min(depth, 4) * 14 }}
            data-current={selected === id}
          >
            {hasChildren ? (
              <button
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
              className={s.label}
              aria-current={selected === id}
              title={name}
              onClick={() => onSelect(id)}
            >
              <Icon aria-hidden data-color={color} />
              <span className="truncate">{name}</span>
            </button>
          </div>
          {open &&
            (children === "error" ? (
              <div className={s.error} role="alert">
                {t("tree.failed")}
                <button onClick={() => onLoad(id)}>{t("library.retry")}</button>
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
  return roots.length ? (
    <ul className={s.tree}>{rows(roots, 0)}</ul>
  ) : (
    <div role="status" className={s.pending}>
      {t("tree.none")}
    </div>
  );
}
