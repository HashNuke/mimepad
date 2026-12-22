import styles from "./Drawing.module.css";
import { useText } from "../i18n";
import { Plus } from "lucide-react";
import { Skeleton, SaveStatus } from "../Controls";
import type { SaveState } from "../types";
import { Excalidraw } from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";
import type {
  ExcalidrawProps,
  ExcalidrawImperativeAPI,
} from "@excalidraw/excalidraw/types";
import { useEffect, useMemo, useRef, type ReactNode, useState } from "react";
import { parseTable } from "./render";
import { Modal } from "../Controls";
export function Drawing({
  protectedContent,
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
> & { protectedContent?: boolean }) {
  const api = useRef<ExcalidrawImperativeAPI | null>(null);
  // Excalidraw persists Mermaid input and library publication settings locally.
  // Keep these dialogs out of protected boards, including keyboard entry points.
  const protectedChange: ExcalidrawProps["onChange"] = (
    elements,
    state,
    files,
  ) => {
    if (state.openSidebar || state.openDialog?.name === "ttd") {
      api.current?.updateScene({
        appState: { openSidebar: null, openDialog: null },
      });
      return;
    }
    onChange?.(elements, state, files);
  };
  return (
    <div className="board" data-protected={protectedContent}>
      <Excalidraw
        validateEmbeddable={protectedContent ? () => false : undefined}
        initialData={initialData}
        theme={theme}
        aiEnabled={protectedContent ? false : undefined}
        onChange={protectedContent ? protectedChange : onChange}
        viewModeEnabled={viewModeEnabled}
        excalidrawAPI={
          protectedContent
            ? (instance) => {
                api.current = instance;
                excalidrawAPI?.(instance);
              }
            : excalidrawAPI
        }
        onLinkOpen={onLinkOpen}
        UIOptions={{
          canvasActions: {
            ...(protectedContent
              ? { export: false as const, saveAsImage: false }
              : {}),
            loadScene: false,
            saveToActiveFile: false,
          },
        }}
      />
    </div>
  );
}
export type Format =
  "Chart" | "Shapes" | "CSV" | "Mermaid" | "MathML" | "PlantUML";
export function InsertSource({
  onClose,
  onInsert,
  format: initial,
  source,
  editing = false,
  renderPreview,
  prepare,
}: {
  onClose: () => void;
  onInsert: (format: Format, text: string) => void;
  format: Format;
  editing?: boolean;
  source: string;
  prepare?: (format: Format, value: string) => Promise<ReactNode>;
  renderPreview?: (format: Format, value: string) => ReactNode;
}) {
  const t = useText();
  const [format, setFormat] = useState(initial);
  const formats = {
    CSV: t("drawing.csv"),
    Chart: t("drawing.chart"),
    MathML: "MathML",
    Mermaid: "Mermaid",
    Shapes: t("drawing.shapes"),
    PlantUML: "PlantUML",
  };
  const key =
    format === "Chart" ? "CSV" : format === "Shapes" ? "Mermaid" : format;
  const [values, setValues] = useState<Record<string, string>>({
    [initial === "Chart" ? "CSV" : initial === "Shapes" ? "Mermaid" : initial]:
      source,
  });
  const value = values[key] ?? "";
  const setValue = (v: string) => setValues({ ...values, [key]: v });
  const table = useMemo(
    () => (format === "CSV" ? parseTable(value) : null),
    [value, format],
  );
  const rows = table?.data ?? [];
  const invalid =
    !!table &&
    (table.errors.length > 0 ||
      rows.some((row) => row.length !== rows[0].length));
  const [result, setResult] = useState<{
    format: Format;
    value: string;
    node: ReactNode;
  }>();
  useEffect(() => {
    setResult(undefined);
    if (!prepare || !value.trim() || invalid) return;
    let current = true;
    const timer = setTimeout(() => {
      prepare(format, value)
        .catch(() => null)
        .then((node) => {
          if (current) setResult({ format, value, node });
        });
    }, 250);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [prepare, format, value, invalid]);
  const pending =
    !!prepare && (result?.format !== format || result.value !== value);
  const preview = prepare ? (
    pending ? null : (
      result?.node
    )
  ) : table ? (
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
  const lastGood = useRef(new Map<Format, ReactNode>());
  useEffect(() => {
    if (value.trim() && !invalid && preview)
      lastGood.current.set(format, preview);
  }, [invalid, format, preview, value]);
  return (
    <Modal
      title={editing ? t("drawing.edit") : t("drawing.new")}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!invalid && value.trim() && preview) onInsert(format, value);
        }}
      >
        <label>
          {t("drawing.format")}
          <select
            className={styles.format}
            value={format}
            disabled={editing}
            onChange={(e) => setFormat(e.target.value as Format)}
          >
            {Object.entries(formats).map(([v, label]) => (
              <option key={v} value={v}>
                {label}
              </option>
            ))}
          </select>
        </label>
        {format === "Shapes" && <small>{t("drawing.warning")}</small>}
        {format === "PlantUML" && <small>{t("drawing.plant")}</small>}
        <label>
          {t("drawing.source")}
          <textarea value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
        <label>
          {t(
            !prepare && rows.length > 20 ? "drawing.first" : "drawing.preview",
          )}
        </label>
        <div className={styles.tableScroll}>
          {!value.trim() ? (
            t("drawing.enter")
          ) : pending && !invalid ? (
            <Skeleton label={t("drawing.preview")} />
          ) : invalid ? (
            <>
              <span role="alert">{t("drawing.error")}</span>
              {lastGood.current.get(format)}
            </>
          ) : (
            (preview ?? (
              <>
                <span role="alert">{t("drawing.unavailable")}</span>
                {lastGood.current.get(format)}
              </>
            ))
          )}
        </div>
        <button
          className="primary"
          disabled={!value.trim() || invalid || !preview}
        >
          {t(editing ? "drawing.edit" : "drawing.add")}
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
        {t("drawing.new")}
      </button>
    </>
  );
}
