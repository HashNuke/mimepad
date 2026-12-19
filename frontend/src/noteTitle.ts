// Derive display metadata only. Never prepend a heading to the document.
export function firstLineTitle(markdown: string) {
  const first = markdown.split(/\r\n?|\n/, 1)[0].trim();
  const title = /^#{1,6}(?:\s|$)/.test(first)
    ? first
        .replace(/^#{1,6}(?:\s+|$)/, "")
        .replace(/\s+#+$/, "")
        .trim()
    : first;
  return Array.from(title).slice(0, 100).join("");
}
