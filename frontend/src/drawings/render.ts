import Papa from "papaparse";
export function requireValid(condition: unknown): asserts condition {
  if (!condition) throw new Error("Unsupported source");
}
function escape(text: string) {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}
function label(x: number, y: number, text: string) {
  return `<text x="${x}" y="${y}" xml:space="preserve">${escape(text)}</text>`;
}
function svg(width: number, height: number, content: string) {
  requireValid(width <= 3000 && height <= 3000);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="monospace" font-size="15" fill="#222538">${content}</svg>`;
}
export function parseTable(source: string) {
  return Papa.parse<string[]>(source.replace(/(?:\r\n|\n|\r)$/, ""), {
    delimiter: ",",
  });
}
export function csvSvg(source: string, chart = false) {
  requireValid(source.length <= 32000);
  const { data: rows, errors } = parseTable(source);
  requireValid(
    !errors.length &&
      rows.length &&
      rows.length <= 90 &&
      rows[0].length <= 25 &&
      rows.every((r) => r.length === rows[0].length),
  );
  if (chart) {
    requireValid(rows.length > 1 && rows[0].length === 2);
    const values = rows.slice(1).map((r) => {
      const n = Number(r[1]);
      requireValid(r[1].trim() && Number.isFinite(n) && n >= 0);
      return n;
    });
    const max = Math.max(...values) || 1;
    const start = 20 + Math.max(...rows.map((r) => r[0].length)) * 10;
    const width = start + 320 + Math.max(...rows.map((r) => r[1].length)) * 10;
    return svg(
      width,
      rows.length * 32,
      rows
        .map(
          ([name, value], i) =>
            label(8, i * 32 + 22, name) +
            (i === 0
              ? label(start, 22, value)
              : `<rect x="${start}" y="${i * 32 + 5}" width="${300 * (values[i - 1] / max)}" height="22" fill="#7355ce"/>` +
                label(start + 310, i * 32 + 22, value)),
        )
        .join(""),
    );
  }
  const lines = rows.map((r) => r.map((c) => c.split(/\r\n?|\n/)));
  const widths = rows[0].map(
    (_, i) =>
      Math.max(
        4,
        ...lines.flatMap((r) => r[i].map((l) => Array.from(l).length)),
      ) *
        10 +
      20,
  );
  let y = 0,
    body = "";
  lines.forEach((row, i) => {
    const height = 12 + Math.max(...row.map((c) => c.length)) * 20;
    let x = 0;
    row.forEach((cell, j) => {
      body += `<rect x="${x}" y="${y}" width="${widths[j]}" height="${height}" fill="${i ? "white" : "#eeeafa"}" stroke="#cbc7dc"/>`;
      cell.forEach((line, k) => (body += label(x + 9, y + 22 + k * 20, line)));
      x += widths[j];
    });
    y += height;
  });
  return svg(
    widths.reduce((a, b) => a + b),
    y,
    body,
  );
}

export function plantLines(source: string) {
  requireValid(
    source.length <= 16000 &&
      !/(?:^|\s)!\w|%\w+\s*\(|<\s*img\b|\b(?:https?|file|data):(?=\S)/im.test(
        source,
      ),
  );
  const lines = source.trim().split(/\r?\n/);
  requireValid(
    lines.length <= 500 &&
      lines[0].trim() === "@startuml" &&
      lines.at(-1)?.trim() === "@enduml",
  );
  return lines;
}
export function checkMermaid(source: string) {
  requireValid(
    source.length <= 12000 &&
      !/%%\{|^\s*---|\b(?:click|href|callback)\b|<\/?[a-z]|@\{|\burl\s*\(|(?:https?|data|javascript):/im.test(
        source,
      ),
  );
}
