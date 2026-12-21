import { FileText, PenTool, Star } from "lucide-react";
import { useText } from "./i18n";
import type { DocumentItem } from "./types";
import styles from "./Library.module.css";
function resultPreview(text: string, term: string, fallback: string) {
  const index = term ? text.toLowerCase().indexOf(term) : -1;
  if (index < 0) return fallback;
  const start = Math.max(0, index - 24);
  const end = index + term.length;
  return (
    <>
      {start > 0 ? "…" : ""}
      {text.slice(start, index)}
      <mark>{text.slice(index, end)}</mark>
      {text.slice(end, end + 100)}
    </>
  );
}
export function EntryContent({
  document: d,
  term,
  remaining,
  location,
}: {
  document: DocumentItem;
  term: string;
  remaining?: string;
  location?: string[];
}) {
  const t = useText();
  const path = location?.join(" › ");
  const Glyph = d.kind === "note" ? FileText : PenTool;
  return (
    <>
      <strong>
        <Glyph aria-label={t(`library.${d.kind}`)} className={d.kind} />
        <span className="truncate">{d.title}</span>
        {!remaining && d.starred && (
          <Star aria-label={t("library.favorite")} className="gold" />
        )}
      </strong>
      <span className={styles.snippet}>
        {term && d.kind === "note"
          ? resultPreview(d.searchText ?? d.snippet, term, d.snippet)
          : d.snippet}
      </span>
      <small>
        {remaining ?? d.date}
        <span>·</span>
        <span className="truncate" title={path}>
          {location && location.length > 3 ? (
            <>
              <span className="sr">{path}</span>
              <span aria-hidden>… › {location.slice(-2).join(" › ")}</span>
            </>
          ) : (
            (path ?? d.folder)
          )}
        </span>
      </small>
    </>
  );
}
