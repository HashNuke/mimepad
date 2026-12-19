import { syntaxTree } from "@codemirror/language";
import {
  StateEffect,
  StateField,
  type EditorState,
  type Range,
} from "@codemirror/state";
import { Decoration, EditorView, WidgetType } from "@codemirror/view";
import { createRoot, type Root } from "react-dom/client";
import Markdown, { type ExtraProps } from "react-markdown";
import gfm from "remark-gfm";
import styles from "./MarkdownEditor.module.css";

const editing = StateEffect.define<boolean>();
const roots = new WeakMap<HTMLElement, Root>();
function offset(node: ExtraProps["node"]) {
  return node?.position?.start.offset;
}
class TableWidget extends WidgetType {
  constructor(readonly source: string) {
    super();
  }
  eq(other: TableWidget) {
    return this.source === other.source;
  }
  toDOM(view: EditorView) {
    const wrapper = document.createElement("div");
    wrapper.className = styles.table;
    wrapper.tabIndex = 0;
    const edit = (target: EventTarget | null) => {
      const cell = target instanceof Element ? target.closest("th,td") : null;
      const start = Number(
        cell?.getAttribute("data-offset") ??
          cell?.closest("tr")?.dataset.end ??
          0,
      );
      const prefix = this.source.slice(start).match(/^\|?[ \t]*/)?.[0] ?? "";
      const anchor = view.posAtDOM(wrapper) + start + prefix.length;
      view.dispatch({
        selection: { anchor },
        effects: editing.of(true),
        scrollIntoView: true,
        userEvent: "select",
      });
      view.focus();
    };
    wrapper.onclick = (e) => edit(e.target);
    wrapper.onkeydown = (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        edit(e.target);
      }
    };
    const root = createRoot(wrapper);
    roots.set(wrapper, root);
    root.render(
      <Markdown
        remarkPlugins={[gfm]}
        allowedElements={[
          "table",
          "thead",
          "tbody",
          "tr",
          "th",
          "td",
          "strong",
          "em",
          "code",
          "del",
          "br",
          "img",
        ]}
        unwrapDisallowed
        components={{
          img: ({ alt }) => <span>{alt || "🖼"}</span>,
          tr: ({ node, ...props }) => (
            <tr {...props} data-end={node?.position?.end.offset} />
          ),
          th: ({ node, ...props }) => (
            <th {...props} scope="col" data-offset={offset(node)} />
          ),
          td: ({ node, ...props }) => (
            <td {...props} data-offset={offset(node)} />
          ),
          table: ({ node, ...props }) => (
            <table
              {...props}
              ref={(element) => {
                if (element) view.requestMeasure();
              }}
            />
          ),
        }}
      >
        {this.source}
      </Markdown>,
    );
    return wrapper;
  }
  destroy(dom: HTMLElement) {
    const root = roots.get(dom);
    if (root) queueMicrotask(() => root.unmount());
  }
}

// Multiline replacements must be provided before CodeMirror computes its viewport.
function tables(state: EditorState, active: boolean) {
  const ranges: Range<Decoration>[] = [];
  syntaxTree(state).iterate({
    enter({ name, from, to }) {
      if (name === "Document") return;
      if (
        name === "Table" &&
        !(
          active &&
          state.selection.ranges.some((r) => r.from <= to && r.to >= from)
        )
      ) {
        ranges.push(
          Decoration.replace({
            block: true,
            inclusive: true,
            widget: new TableWidget(state.sliceDoc(from, to)),
          }).range(from, to),
        );
      }
      return false;
    },
  });
  return { active, decorations: Decoration.set(ranges) };
}
const field = StateField.define<ReturnType<typeof tables>>({
  create: (state) => tables(state, false),
  update(value, tr) {
    let active = value.active;
    for (const effect of tr.effects)
      if (effect.is(editing)) active = effect.value;
    if (
      tr.docChanged ||
      tr.selection ||
      active !== value.active ||
      syntaxTree(tr.startState) !== syntaxTree(tr.state)
    )
      return tables(tr.state, active);
    return value;
  },
  provide: (field) => EditorView.decorations.from(field, (v) => v.decorations),
});
export const tablePreview = (focused: boolean) => [
  field.init((state) => tables(state, focused)),
  EditorView.focusChangeEffect.of((_, focused) => editing.of(focused)),
];
