import type { Parent, Root } from "mdast";

// Keep this an exact subset of Pandoc / GitLab image attributes. Unknown
// attributes, units and ordinary text must survive as literal Markdown.
export function imageWidth(text: string) {
  const match = /^\{width=([1-9]\d{0,4})(?:px)?\}/.exec(text);
  return match && { width: Number(match[1]), length: match[0].length };
}

export function remarkImageWidths() {
  return (tree: Root, file: { value: unknown }) => {
    const source = String(file.value);
    function walk(node: Parent) {
      node.children.forEach((child, i) => {
        if ("children" in child) walk(child);
        if (
          child.type !== "image" ||
          !/^(?:https?:\/\/[^/\s]+)?\/api\/(?:w\/\d+\/)?attachments\/[\w.-]+$/.test(
            child.url,
          )
        )
          return;
        const next = node.children[i + 1];
        const from = child.position?.end.offset;
        if (next?.type !== "text" || from === undefined) return;
        const size = imageWidth(source.slice(from, from + 24));
        if (
          !size ||
          !next.value.startsWith(source.slice(from, from + size.length))
        )
          return;
        child.data = {
          ...child.data,
          hProperties: { ...child.data?.hProperties, width: size.width },
        };
        next.value = next.value.slice(size.length);
      });
    }
    walk(tree);
  };
}
