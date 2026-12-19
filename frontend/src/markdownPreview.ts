import { syntaxTree } from "@codemirror/language";
import { StateEffect, type Range } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  ViewPlugin,
  WidgetType,
  type ViewUpdate,
} from "@codemirror/view";
import styles from "./MarkdownEditor.module.css";

export const refreshPreview = StateEffect.define<null>();
export type ResolveImage = (path: string) => string | undefined;

class Figure extends WidgetType {
  constructor(
    readonly url: string,
    readonly alt: string,
  ) {
    super();
  }
  eq(other: Figure) {
    return this.url === other.url && this.alt === other.alt;
  }
  toDOM(view: EditorView) {
    const img = document.createElement("img");
    img.src = this.url;
    img.alt = this.alt;
    img.className = styles.figure;
    img.onload = () => view.requestMeasure();
    return img;
  }
  ignoreEvent() {
    return false;
  }
}
class Task extends WidgetType {
  constructor(
    readonly checked: boolean,
    readonly label: string,
  ) {
    super();
  }
  eq(other: Task) {
    return this.checked === other.checked && this.label === other.label;
  }
  toDOM(view: EditorView) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = this.checked;
    box.setAttribute("aria-label", this.label);
    box.className = styles.task;
    box.onchange = () => {
      const pos = view.posAtDOM(box);
      view.dispatch({
        changes: {
          from: pos + 1,
          to: pos + 2,
          insert: box.checked ? "x" : " ",
        },
        userEvent: "input",
      });
    };
    return box;
  }
}

const marks: Record<string, string> = {
  StrongEmphasis: styles.strong,
  Emphasis: styles.em,
  Strikethrough: styles.strike,
  InlineCode: styles.code,
  Link: styles.link,
  CodeText: styles.blockCode,
};
function decorate(view: EditorView, resolve: ResolveImage) {
  const { state } = view;
  const ranges: Range<Decoration>[] = [];
  const tree = syntaxTree(state);
  const selected = (from: number, to: number) =>
    view.hasFocus &&
    state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  function hide(from: number, to: number) {
    if (from < to) ranges.push(Decoration.replace({}).range(from, to));
  }
  const { from, to } = view.viewport;
  tree.iterate({
    from,
    to,
    enter(ref) {
      const { name, from: a, to: b, node } = ref;
      if (name.startsWith("ATXHeading") || name.startsWith("SetextHeading")) {
        ranges.push(
          Decoration.line({
            class:
              styles.heading + " " + (name.endsWith("1") ? styles.large : ""),
          }).range(state.doc.lineAt(a).from),
        );
      }
      if (Object.hasOwn(marks, name))
        ranges.push(Decoration.mark({ class: marks[name] }).range(a, b));
      if (name === "Image") {
        const match =
          /^!\[([^\]\n]*)\]\((\/(?:drawings|api\/attachments)\/[\w.-]+)\)$/.exec(
            state.sliceDoc(a, b),
          );
        if (match && !selected(a, b)) {
          const url = resolve(match[2]);
          if (url)
            ranges.push(
              Decoration.replace({ widget: new Figure(url, match[1]) }).range(
                a,
                b,
              ),
            );
        }
        return false;
      }
      if (name === "TaskMarker") {
        const line = state.doc.lineAt(a);
        if (!selected(line.from, line.to)) {
          const label = state.sliceDoc(b, line.to).trim();
          ranges.push(
            Decoration.replace({
              widget: new Task(state.sliceDoc(a, b) !== "[ ]", label),
            }).range(a, b),
          );
        }
      }
      if (
        name === "ListMark" &&
        node.nextSibling?.name === "Task" &&
        !selected(a, state.doc.lineAt(a).to)
      )
        hide(a, node.nextSibling.from);
      const parent = node.parent;
      if (!parent || selected(parent.from, parent.to)) return;
      if (name === "HeaderMark" && parent.name.startsWith("ATXHeading")) {
        hide(a, b + (state.sliceDoc(b, b + 1) === " " ? 1 : 0));
      } else if (
        name === "EmphasisMark" ||
        name === "StrikethroughMark" ||
        (name === "CodeMark" && parent.name === "InlineCode")
      ) {
        hide(a, b);
      } else if (
        name === "LinkMark" &&
        parent.name === "Link" &&
        state.doc.lineAt(parent.from).to >= parent.to
      ) {
        if (a === parent.from) hide(a, b);
        else if (state.sliceDoc(a, b) === "]") hide(a, parent.to);
      }
    },
  });
  return Decoration.set(ranges, true);
}
export function livePreview(resolve: ResolveImage) {
  return ViewPlugin.fromClass(
    class {
      decorations;
      constructor(view: EditorView) {
        this.decorations = decorate(view, resolve);
      }
      update(update: ViewUpdate) {
        if (
          update.docChanged ||
          update.selectionSet ||
          update.focusChanged ||
          update.viewportChanged ||
          syntaxTree(update.startState) !== syntaxTree(update.state) ||
          update.transactions.some((tr) =>
            tr.effects.some((e) => e.is(refreshPreview)),
          )
        ) {
          this.decorations = decorate(update.view, resolve);
        }
      }
    },
    { decorations: (p) => p.decorations },
  );
}
