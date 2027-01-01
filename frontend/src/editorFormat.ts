import { syntaxTree } from "@codemirror/language";
import { EditorView } from "@codemirror/view";

type ListStyle = "bullet" | "number" | "task";
function protectedLine(view: EditorView, pos: number) {
  for (
    let node: ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]> | null =
      syntaxTree(view.state).resolveInner(pos, 1);
    node;
    node = node.parent
  ) {
    if (["CodeBlock", "FencedCode", "Table", "Blockquote"].includes(node.name))
      return true;
    // Changing only the marker width can detach children or continuation
    // lines. Leave these structured items untouched.
    if (
      node.name === "ListItem" &&
      view.state.doc.lineAt(node.from).to < node.to
    )
      return true;
  }
  return false;
}

export function changeList(view: EditorView, style: ListStyle) {
  const { doc, selection } = view.state;
  const { from, to, empty } = selection.main;
  const last = doc.lineAt(empty ? to : to - 1).number;
  const rows = [];
  for (let i = doc.lineAt(from).number; i <= last; i++) {
    const line = doc.line(i);
    if (!empty && !line.text.trim()) continue;
    const prefix =
      /^([ \t]*)(?:([-+*]|\d{1,9}[.)])([ \t]+)(?:\[([ xX])\](?:[ \t]+|$))?)?/.exec(
        line.text,
      )!;
    const at = line.from + prefix[1].length;
    if (protectedLine(view, at)) return;
    const current: ListStyle | undefined = prefix[4]
      ? "task"
      : !prefix[2]
        ? undefined
        : /^\d/.test(prefix[2])
          ? "number"
          : "bullet";
    rows.push({
      from: at,
      to: line.from + prefix[0].length,
      current,
      checked: prefix[4],
    });
  }
  const remove = rows.every((r) => r.current === style);
  const changes = rows.map((row, i) => ({
    from: row.from,
    to: row.to,
    insert: remove
      ? ""
      : style === "bullet"
        ? "- "
        : style === "number"
          ? i + 1 + ". "
          : "- [" + (row.checked ?? " ") + "] ",
  }));
  const first = changes[0];
  if (!first) return;
  view.dispatch({
    changes,
    selection:
      empty && from <= first.to
        ? { anchor: first.from + first.insert.length }
        : undefined,
    scrollIntoView: true,
    userEvent: "input.format",
  });
  view.focus();
}

function checkTask(view: EditorView) {
  const { doc, selection } = view.state;
  const line = doc.lineAt(selection.main.head);
  let changed = false;
  syntaxTree(view.state).iterate({
    from: line.from,
    to: line.to,
    enter({ name, from, to }) {
      if (name === "TaskMarker" && from >= line.from && to <= line.to) {
        const insert =
          view.state.sliceDoc(from + 1, from + 2) === " " ? "x" : " ";
        view.dispatch({
          changes: { from: from + 1, to: from + 2, insert },
          userEvent: "input.format",
        });
        changed = true;
      }
    },
  });
  return changed;
}

export function editLink(view: EditorView) {
  const { from, to } = view.state.selection.main;
  let link = false;
  let url: { anchor: number; head: number } | undefined;
  syntaxTree(view.state).iterate({
    from,
    to,
    enter({ name, from: a, to: b, node }) {
      if (name === "Link" && a <= from && b >= to) {
        link = true;
        const dest = node.getChild("URL");
        if (dest) url = { anchor: dest.from, head: dest.to };
        else if (view.state.sliceDoc(b - 2, b) === "()")
          url = { anchor: b - 1, head: b - 1 };
      }
    },
  });
  if (url) view.dispatch({ selection: url, scrollIntoView: true });
  else if (!link) {
    const label = view.state.sliceDoc(from, to);
    const anchor = label ? from + label.length + 3 : from + 1;
    view.dispatch({
      changes: { from, to, insert: "[" + label + "](https://)" },
      selection: { anchor, head: label ? anchor + 8 : anchor },
      userEvent: "input.format",
      scrollIntoView: true,
    });
  }
  view.focus();
}

export function formatKeys(heading: (view: EditorView, level: number) => void) {
  return EditorView.domEventHandlers({
    keydown(e, view) {
      if (e.defaultPrevented || e.isComposing || e.getModifierState("AltGraph"))
        return false;
      const mac = navigator.platform.includes("Mac");
      if (mac ? !e.metaKey || e.ctrlKey : !e.ctrlKey || e.metaKey) return false;
      const key = e.code || e.key;
      const digit = /^(?:Digit)?([0-9])$/.exec(key)?.[1];
      if (
        !e.shiftKey &&
        e.altKey === !mac &&
        (key === "KeyK" || e.key.toLowerCase() === "k")
      ) {
        editLink(view);
        e.stopPropagation();
      } else if (!e.shiftKey && e.altKey && digit && Number(digit) <= 6)
        heading(view, Number(digit));
      else if (!e.shiftKey && e.altKey && key === "Enter")
        return checkTask(view);
      else if (e.shiftKey && !e.altKey && digit && Number(digit) >= 7)
        changeList(
          view,
          digit === "7" ? "number" : digit === "8" ? "bullet" : "task",
        );
      else return false;
      return true;
    },
  });
}
