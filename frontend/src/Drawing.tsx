import styles from "./Drawing.module.css";
import { useText } from "./i18n";
import { Plus } from "lucide-react";
import { SaveStatus } from "./Controls";
import type { SaveState } from "./types";
import { Excalidraw } from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";
import type { ExcalidrawProps } from "@excalidraw/excalidraw/types";
import { useEffect, useMemo, useRef, type ReactNode, useState } from "react";
import Papa from "papaparse";
import { Modal } from "./Controls";
export function Drawing({
  initialData,
  theme,
  onChange,
  viewModeEnabled,
  excalidrawAPI,
  onLinkOpen,
}: Pick<
  ExcalidrawProps,
  | "initialData"
  | "theme"
  | "onChange"
  | "viewModeEnabled"
  | "excalidrawAPI"
  | "onLinkOpen"
>) {
  return (
    <div className="board">
      <Excalidraw
        initialData={initialData}
        theme={theme}
        onChange={onChange}
        viewModeEnabled={viewModeEnabled}
        excalidrawAPI={excalidrawAPI}
        onLinkOpen={onLinkOpen}
        UIOptions={{
          canvasActions: { loadScene: false, saveToActiveFile: false },
        }}
      />
    </div>
  );
}
export type Format = "CSV" | "Mermaid" | "MathML" | "PlantUML";
export function InsertSource({
  onClose,
  onInsert,
  format,
  source,
  renderPreview,
}: {
  onClose: () => void;
  onInsert: (format: Format, text: string) => void;
  format: Format;
  source: string;
  renderPreview?: (format: Format, value: string) => ReactNode;
}) {
  const t = useText();
  const [value, setValue] = useState(source);
  const table = useMemo(
    () =>
      format === "CSV"
        ? Papa.parse<string[]>(value, { skipEmptyLines: true })
        : null,
    [value, format],
  );
  const rows = table?.data ?? [];
  const invalid =
    !!table &&
    (table.errors.length > 0 ||
      rows.some((row) => row.length !== rows[0].length));
  const preview = table ? (
    <table>
      {rows.slice(0, 20).map((row, i) => (
        <tbody key={i}>
          <tr>
            {row.map((v, j) =>
              i === 0 ? <th key={j}>{v}</th> : <td key={j}>{v}</td>,
            )}
          </tr>
        </tbody>
      ))}
    </table>
  ) : (
    renderPreview?.(format, value)
  );
  const lastGood = useRef<ReactNode>(null);
  useEffect(() => {
    if (!table && preview) lastGood.current = preview;
  }, [table, preview]);
  return (
    <Modal
      title={t("drawing.insert", { format: table ? t("drawing.csv") : format })}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!invalid && value.trim() && preview) onInsert(format, value);
        }}
      >
        <label>
          {t("drawing.source")}
          <textarea value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
        <label>
          {t(rows.length > 20 ? "drawing.first" : "drawing.preview")}
        </label>
        <div className={styles.tableScroll}>
          {!value.trim() ? (
            t("drawing.enter")
          ) : invalid ? (
            <span role="alert">{t("drawing.error")}</span>
          ) : (
            (preview ?? (
              <>
                <span role="alert">{t("drawing.unavailable")}</span>
                {lastGood.current && <div>{lastGood.current}</div>}
              </>
            ))
          )}
        </div>
        <button
          className="primary"
          disabled={!value.trim() || invalid || !preview}
        >
          {t("drawing.add")}
        </button>
      </form>
    </Modal>
  );
}
export function DrawingTools({
  state,
  onInsert,
}: {
  state: SaveState;
  onInsert: () => void;
}) {
  const t = useText();
  return (
    <>
      <SaveStatus state={state} />
      <button
        className="outline"
        disabled={state === "readonly"}
        onClick={onInsert}
      >
        <Plus />
        {t("drawing.csv")}
      </button>
    </>
  );
}
