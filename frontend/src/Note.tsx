import { useRef } from "react";
import Markdown from "react-markdown";
import gfm from "remark-gfm";
import {
  Bold,
  Italic,
  Heading2,
  Code,
  Link2,
  ImagePlus,
  List,
  ListChecks,
  Clock3,
  CalendarDays,
  PencilLine,
  BookOpen,
  ArrowUpRight,
  PenTool,
  Check,
  FileText,
} from "lucide-react";
import { IconButton, SaveStatus, Modal } from "./Controls";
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
  onImage: (file: File, position: number) => void;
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
            Read
          </>
        ) : (
          <>
            <PencilLine />
            Edit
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
  const text = useRef<HTMLTextAreaElement>(null);
  const file = useRef<HTMLInputElement>(null);
  function insert(start: string, end = "") {
    const el = text.current!;
    const a = el.selectionStart,
      b = el.selectionEnd;
    const selection = source.slice(a, b);
    onChange(source.slice(0, a) + start + selection + end + source.slice(b));
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(a + start.length, b + start.length);
    });
  }
  const buttons = [
    ["Heading", Heading2, "## ", ""],
    ["Bold", Bold, "**", "**"],
    ["Italic", Italic, "*", "*"],
    ["Inline code", Code, "`", "`"],
    ["Bulleted list", List, "- ", ""],
    ["Task list", ListChecks, "- [ ] ", ""],
    ["Link", Link2, "[", "](https://)"],
  ] as const;
  return (
    <section className="paper">
      {(state === "failed" || state === "conflict") && (
        <div className="notice" role="alert">
          {state === "failed"
            ? "Couldn’t save. Your draft is still here."
            : "Another edit arrived. Your draft is safe."}
          <button onClick={state === "failed" ? onRetry : onCompare}>
            {state === "failed" ? "Retry" : "Compare versions"}
          </button>
        </div>
      )}
      <article className={editing ? "editing" : ""}>
        <h1>{title}</h1>
        <div className="meta">
          <span>
            <CalendarDays />
            {created}
          </span>
          <span>
            <Clock3 />
            Edited {modified}
          </span>
        </div>
        {editing ? (
          <>
            <div className="format" aria-label="Markdown formatting">
              {buttons.map(([label, Icon, a, b]) => (
                <IconButton
                  label={label}
                  key={label}
                  onClick={() => insert(a, b)}
                >
                  <Icon />
                </IconButton>
              ))}
              <IconButton
                label="Attach image"
                onClick={() => file.current?.click()}
              >
                <ImagePlus />
              </IconButton>
              <input
                type="file"
                ref={file}
                hidden
                accept="image/*"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) onImage(f, text.current!.selectionStart);
                  e.target.value = "";
                }}
              />
              <span>
                <FileText />
                Markdown
              </span>
            </div>
            <textarea
              className="source"
              ref={text}
              value={source}
              placeholder="Start writing…"
              aria-label="Markdown source"
              onChange={(e) => onChange(e.target.value)}
              onPaste={(e) => {
                const f = e.clipboardData.files[0];
                if (f?.type.startsWith("image/")) {
                  e.preventDefault();
                  onImage(f, e.currentTarget.selectionStart);
                }
              }}
            />
          </>
        ) : (
          <div className="prose">
            <Markdown
              remarkPlugins={[gfm]}
              components={{
                img: ({ src, alt }) => {
                  if (typeof src !== "string") return null;
                  const item = figure?.(src);
                  if (item)
                    return (
                      <button className="figure" onClick={item.open}>
                        <span className="preview">
                          <img
                            src={item.previewURL || undefined}
                            alt={alt ?? item.label}
                          />
                        </span>
                        <span className="caption">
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
                    className="task"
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
  return (
    <Modal title="Compare versions" onClose={onClose}>
      <h3>Your draft</h3>
      <pre>{draft}</pre>
      <h3>Latest version</h3>
      <pre>{latest}</pre>
      <div className="conflict-actions">
        <button onClick={onReload}>Use latest</button>
        <button className="primary" onClick={onKeep}>
          Keep my draft
        </button>
      </div>
    </Modal>
  );
}
