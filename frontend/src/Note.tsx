import {
  createContext,
  useContext,
  useId,
  useState,
  type ReactNode,
} from "react";
import { useText } from "./i18n";
import { remarkImageWidths } from "./imageWidths";
import { NoteImage } from "./NoteImage";
import { MarkdownEditor } from "./MarkdownEditor";
import styles from "./Note.module.css";

import Markdown from "react-markdown";
import gfm from "remark-gfm";
import {
  Clock3,
  CalendarDays,
  ArrowUpRight,
  PenTool,
  Check,
} from "lucide-react";
import { Modal } from "./Controls";
import type { SaveState } from "./types";
export interface NoteProps {
  title: string;
  source: string;
  modified: string;
  created: string;
  state: SaveState;
  onChange: (value: string) => void;
  onRetry: () => void;
  onCompare: () => void;
  onImage: (file: File) => string | Promise<string>;
  links?: Record<string, string>;
  resolveImage?: (src: string) => string;
  figure?: (
    src: string,
  ) => { label: string; previewURL: string; open: () => void } | undefined;
}
const ImageContext = createContext<Pick<NoteProps, "figure" | "resolveImage">>(
  {},
);
function ReadOnlyImage({ src, alt, width }: React.ComponentProps<"img">) {
  const { figure, resolveImage } = useContext(ImageContext);

  if (typeof src !== "string") return null;
  const item = figure?.(src);
  if (item)
    return (
      <button className={styles.figure} onClick={item.open}>
        <span className={styles.preview}>
          <img src={item.previewURL || undefined} alt={alt ?? item.label} />
        </span>
        <span className={styles.caption}>
          <PenTool />
          {item.label}
          <ArrowUpRight />
        </span>
      </button>
    );
  const url =
    resolveImage?.(src) ?? (src.startsWith("/api/attachments/") ? src : "");
  return url ? (
    <NoteImage
      key={url}
      image={{ url, alt: alt ?? "", width: width ? Number(width) : undefined }}
    />
  ) : (
    <span>{alt}</span>
  );
}
export function Note({
  title,
  source,
  created,
  modified,
  onChange,
  onImage,
  state,
  onRetry,
  onCompare,
  figure,
  resolveImage,
  links,
}: NoteProps) {
  const t = useText();
  const renderDocument = (body: ReactNode) => (
    <section className={styles.paper}>
      {(state === "failed" || state === "conflict") && (
        <div className={styles.notice} role="alert">
          {state === "failed" ? t("note.failed") : t("note.conflict")}
          <button onClick={state === "failed" ? onRetry : onCompare}>
            {state === "failed" ? t("shared.retry") : t("note.compare")}
          </button>
        </div>
      )}
      <article aria-label={title}>
        {body}
        {state === "readonly" && (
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
        )}
      </article>
    </section>
  );
  if (state !== "readonly")
    return (
      <MarkdownEditor
        source={source}
        onChange={onChange}
        onImage={onImage}
        link={(url) => links?.[url]}
        resolve={(url) => figure?.(url) ?? resolveImage?.(url)}
        renderDocument={renderDocument}
        toolbarEnd={<EditedDate created={created} modified={modified} />}
      />
    );
  return renderDocument(
    <div className={styles.prose}>
      <ImageContext.Provider value={{ figure, resolveImage }}>
        <Markdown
          remarkPlugins={[gfm, remarkImageWidths]}
          components={{
            a: ({ href, children, title }) => (
              <a
                href={
                  href && Object.hasOwn(links ?? {}, href)
                    ? links?.[href]
                    : href
                }
                title={title}
              >
                {children}
              </a>
            ),
            img: ReadOnlyImage,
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
      </ImageContext.Provider>
    </div>,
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

function EditedDate({
  created,
  modified,
}: Pick<NoteProps, "created" | "modified">) {
  const t = useText(),
    id = useId();
  const [show, setShow] = useState(false);
  return (
    <div
      className={styles.edited}
      onMouseEnter={() => setShow(true)}
      onMouseLeave={() => setShow(false)}
    >
      <button
        type="button"
        aria-describedby={id}
        aria-label={t("note.edited", { when: modified })}
        onFocus={() => setShow(true)}
        onBlur={() => setShow(false)}
        onClick={() => setShow(true)}
        onKeyDown={(e) => {
          if (e.key === "Escape") setShow(false);
        }}
      >
        <Clock3 />
        <span>{t("note.edited", { when: modified })}</span>
        <span>{modified}</span>
      </button>
      <span id={id} hidden={!show} role="tooltip">
        <span aria-hidden>{t("note.edited", { when: modified })}</span>
        {t("note.created", { when: created })}
      </span>
    </div>
  );
}
