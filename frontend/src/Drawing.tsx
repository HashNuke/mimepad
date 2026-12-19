import { Plus } from "lucide-react";
import { SaveStatus } from "./Controls";
import type { SaveState } from "./types";
import { Excalidraw } from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";
import type { ExcalidrawProps } from "@excalidraw/excalidraw/types";
import { useMemo, type ReactNode, useState } from "react";
import Papa from "papaparse";
import { Modal } from "./Controls";
export function Drawing({
  initialData,
  theme,
  onChange,
  viewModeEnabled,
  excalidrawAPI,
}: Pick<
  ExcalidrawProps,
  "initialData" | "theme" | "onChange" | "viewModeEnabled" | "excalidrawAPI"
>) {
  return (
    <div className="board">
      <Excalidraw
        initialData={initialData}
        theme={theme}
        onChange={onChange}
        viewModeEnabled={viewModeEnabled}
        excalidrawAPI={excalidrawAPI}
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
  return (
    <Modal
      title={"Insert " + format + (table ? " table" : "")}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!invalid && value.trim() && preview) onInsert(format, value);
        }}
      >
        <label>
          Source
          <textarea value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
        <label>Preview{rows.length > 20 ? " (first 20 rows)" : ""}</label>
        <div className="table-scroll">
          {!value.trim() ? (
            "Enter source to preview"
          ) : invalid ? (
            <span role="alert">
              Check the quotes and number of columns in each row.
            </span>
          ) : (
            (preview ?? "Preview unavailable")
          )}
        </div>
        <button
          className="primary"
          disabled={!value.trim() || invalid || !preview}
        >
          Insert into drawing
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
  return (
    <>
      <SaveStatus state={state} />
      <button
        className="outline"
        disabled={state === "readonly"}
        onClick={onInsert}
      >
        <Plus />
        CSV table
      </button>
    </>
  );
}
