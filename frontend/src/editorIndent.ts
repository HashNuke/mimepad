import { Prec } from "@codemirror/state";
import { syntaxTree } from "@codemirror/language";
import { insertNewlineContinueMarkupCommand } from "@codemirror/lang-markdown";
import { keymap, type EditorView } from "@codemirror/view";

type Node = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;
function ancestor(node: Node | null, name: string) {
  while (node && node.name !== name) node = node.parent;
  return node;
}

function indent(view: EditorView, out: boolean) {
  const { state } = view;
  const { doc, selection } = state;
  const { from, to, empty } = selection.main;
  const tree = syntaxTree(state);
  const first = doc.lineAt(from);
  const last = doc.lineAt(empty ? to : to - 1);
  const changes = [];
  const offsets = new Map<number, number>();
  for (let n = first.number; n <= last.number; n++) {
    const line = doc.line(n);
    const leading = line.text.match(/^[ \t]*/)![0];
    const node = tree.resolveInner(line.from + leading.length, 1);
    const code = ancestor(node, "FencedCode") || ancestor(node, "CodeBlock");
    const item = code ? null : ancestor(node, "ListItem");
    // Shift the full item, including continuation lines and nested children.
    const start = item ? doc.lineAt(item.from).number : n;
    const end = item ? doc.lineAt(item.to).number : n;
    let step = 2;
    if (item) {
      if (start < n && n !== first.number) return true;
      // All selected siblings move under the same preceding item. The
      // indentation comes from its marker, including two-digit numbers.
      const list = item.parent!;
      const cached = offsets.get(list.from);
      if (cached !== undefined) step = cached;
      else {
        const parent = list.parent;
        const reference = out
          ? parent?.name === "ListItem"
            ? parent
            : null
          : item.prevSibling;
        if (!out && !reference) return true;
        const marker = reference?.getChild("ListMark");
        if (marker) {
          const suffix = doc.lineAt(marker.to);
          const spaces =
            /^ {1,4}(?! )/.exec(suffix.text.slice(marker.to - suffix.from))?.[0]
              .length ?? 1;
          step = marker.to - marker.from + spaces;
        }
        offsets.set(list.from, step);
      }
    } else if (!out && empty && from > line.from + leading.length) {
      changes.push({ from, insert: " ".repeat(2 - ((from - line.from) % 2)) });
      break;
    }
    const root = doc.line(start);
    const whitespace = root.text.match(/^[ \t]*/)![0];
    if (out) step = Math.min(step, whitespace.length);
    else if (!code && !item)
      step = Math.min(step, Math.max(0, 3 - whitespace.length));
    for (let i = start; i <= end && step; i++) {
      const target = doc.line(i);
      if (!target.length && !empty) continue;
      if (out) {
        const remove = target.text.match(/^[ \t]*/)![0].slice(0, step);
        if (remove)
          changes.push({ from: target.from, to: target.from + remove.length });
      } else changes.push({ from: target.from, insert: " ".repeat(step) });
    }
    n = end;
  }
  if (changes.length) {
    const edits = state.changes(changes);
    view.dispatch({
      changes: edits,
      selection: empty ? { anchor: edits.mapPos(from, 1) } : undefined,
      scrollIntoView: true,
      userEvent: "input.indent",
    });
  }
  return true;
}

function continuation(view: EditorView) {
  const { state } = view;
  const { from, empty } = state.selection.main;
  if (!empty) return false;
  const node = syntaxTree(state).resolveInner(from, -1);
  if (ancestor(node, "FencedCode") || ancestor(node, "CodeBlock")) return false;
  const item = ancestor(node, "ListItem");
  const marker = item?.getChild("ListMark");
  if (!marker || from < marker.to) return false;
  const line = state.doc.lineAt(marker.from);
  const prefix = state.sliceDoc(line.from, marker.from);
  if (prefix.trim()) return false;
  const insert = "\n" + prefix + " ".repeat(marker.to - marker.from + 1);
  view.dispatch({
    ...state.replaceSelection(insert),
    scrollIntoView: true,
    userEvent: "input",
  });
  return true;
}

export const editorIndent = Prec.highest(
  keymap.of([
    { key: "Tab", run: (v) => indent(v, false), shift: (v) => indent(v, true) },
    { key: "Shift-Enter", run: continuation },
    {
      key: "Enter",
      run: insertNewlineContinueMarkupCommand({ nonTightLists: false }),
    },
  ]),
);
