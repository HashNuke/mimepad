import { useText } from "./i18n";
import { MarkdownEditor } from "./MarkdownEditor";
import styles from "./Note.module.css";

import Markdown from "react-markdown";
import gfm from "remark-gfm";
import {
  Clock3,
  CalendarDays,
  PencilLine,
  BookOpen,
  ArrowUpRight,
  PenTool,
  Check,
} from "lucide-react";
import { SaveStatus, Modal } from "./Controls";
import type { SaveState } from "./types";
export interface NoteProps {
  title: string;
  source: string;
  modified: string;
  created: string;
  state: SaveState;
  editing: boolean;
  onChange: (value: string) => void;
  onEdit: () => void;
  onRetry: () => void;
  onCompare: () => void;
  onImage: (file: File) => string;
  resolveImage?: (src: string) => string;
  figure?: (
    src: string,
  ) => { label: string; previewURL: string; open: () => void } | undefined;
}
export function NoteTools({
  editing,
  state,
  onEdit,
}: Pick<NoteProps, "editing" | "state" | "onEdit">) {
  const t = useText();
  return (
    <>
      <SaveStatus state={state} />
      <button
        className="outline"
        onClick={onEdit}
        disabled={state === "readonly"}
      >
        {editing ? (
          <>
            <BookOpen />
            {t("note.read")}
          </>
        ) : (
          <>
            <PencilLine />
            {t("note.edit")}
          </>
        )}
      </button>
    </>
  );
}
export function Note({
  title,
  source,
  created,
  modified,
  editing,
  onChange,
  onImage,
  state,
  onRetry,
  onCompare,
  figure,
  resolveImage,
}: NoteProps) {
  const t = useText();
  return (
    <section className={styles.paper}>
      {(state === "failed" || state === "conflict") && (
        <div className={styles.notice} role="alert">
          {state === "failed" ? t("note.failed") : t("note.conflict")}
          <button onClick={state === "failed" ? onRetry : onCompare}>
            {state === "failed" ? t("shared.retry") : t("note.compare")}
          </button>
        </div>
      )}
      <article className={editing ? "editing" : ""}>
        <h1>{title}</h1>
        <div className={styles.meta}>
          <span>
            <CalendarDays />
            {created}
          </span>
          <span>
            <Clock3 />
            {t("note.edited", { when: modified })}
          </span>
        </div>
        {editing ? (
          <MarkdownEditor
            source={source}
            onChange={onChange}
            onImage={onImage}
            resolve={(url) => figure?.(url)?.previewURL ?? resolveImage?.(url)}
          />
        ) : (
          <div className={styles.prose}>
            <Markdown
              remarkPlugins={[gfm]}
              components={{
                img: ({ src, alt }) => {
                  if (typeof src !== "string") return null;
                  const item = figure?.(src);
                  if (item)
                    return (
                      <button className={styles.figure} onClick={item.open}>
                        <span className={styles.preview}>
                          <img
                            src={item.previewURL || undefined}
                            alt={alt ?? item.label}
                          />
                        </span>
                        <span className={styles.caption}>
                          <PenTool />
                          {item.label}
                          <ArrowUpRight />
                        </span>
                      </button>
                    );
                  return src.startsWith("/api/attachments/") ? (
                    <img src={resolveImage?.(src) ?? src} alt={alt ?? ""} />
                  ) : (
                    <span>{alt}</span>
                  );
                },
                input: ({ checked }) => (
                  <span
                    className={styles.task}
                    role="checkbox"
                    aria-checked={!!checked}
                    aria-disabled="true"
                  >
                    {checked && <Check />}
                  </span>
                ),
              }}
            >
              {source}
            </Markdown>
          </div>
        )}
      </article>
    </section>
  );
}
export function CompareVersions({
  draft,
  latest,
  onClose,
  onKeep,
  onReload,
}: {
  draft: string;
  latest: string;
  onClose: () => void;
  onKeep: () => void;
  onReload: () => void;
}) {
  const t = useText();
  return (
    <Modal title={t("note.compare")} onClose={onClose}>
      <h3>{t("note.draft")}</h3>
      <pre>{draft}</pre>
      <h3>{t("note.latest")}</h3>
      <pre>{latest}</pre>
      <div className={styles.conflictActions}>
        <button onClick={onReload}>{t("note.reload")}</button>
        <button className="primary" onClick={onKeep}>
          {t("note.keep")}
        </button>
      </div>
    </Modal>
  );
}
