import { isolateHistory } from "@codemirror/commands";
import { imageWidth } from "./imageWidths";
import { syntaxTree } from "@codemirror/language";
import { markdownLanguage } from "@codemirror/lang-markdown";
import type { Gallery, Photo } from "./ImageViewer";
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
type DrawingLink = { previewURL: string; label: string; open: () => void };
export type ResolveImage = (path: string) => string | DrawingLink | undefined;

const imagePattern =
  /^!\[([^\]\n]*)\]\(((?:https?:\/\/[^/\s]+)?\/(?:drawings|w\/[\w-]+\/drawings|api\/(?:w\/\d+\/)?attachments)\/[\w.-]+)(?:[ \t]+["'(].*["')])?\)$/;
export type InlinePhoto = Photo & { width?: number; canResize: boolean };

function widthAt(view: EditorView, from: number) {
  const rest = view.state.sliceDoc(
    from,
    Math.min(from + 24, view.state.doc.length),
  );
  const size = imageWidth(rest);
  return {
    width: size?.width,
    end: from + (size?.length ?? 0),
    canResize: !!size || !rest.startsWith("{"),
  };
}

export function resizePhoto(
  view: EditorView,
  element: HTMLElement,
  width?: number,
) {
  const start = view.posAtDOM(element);
  const image = syntaxTree(view.state).resolveInner(start + 1).parent;
  if (image?.name !== "Image" || image.from !== start) return;
  const current = widthAt(view, image.to);
  if (!current.canResize || current.width === width) return;
  view.dispatch({
    changes: {
      from: image.to,
      to: current.end,
      insert: width === undefined ? "" : "{width=" + width + "}",
    },
    annotations: isolateHistory.of("full"),
    userEvent: "input.resize",
  });
}

export type MountPhoto = (
  node: HTMLSpanElement,
  photo: InlinePhoto,
  view: EditorView,
) => void;
type PhotoHooks = {
  mount: MountPhoto;
  unmount: (node: HTMLSpanElement) => void;
};

class Attachment extends WidgetType {
  constructor(
    readonly photo: InlinePhoto,
    readonly hooks: PhotoHooks,
  ) {
    super();
  }
  eq(other: Attachment) {
    return (
      this.photo.url === other.photo.url &&
      this.photo.alt === other.photo.alt &&
      this.photo.width === other.photo.width &&
      this.photo.canResize === other.photo.canResize
    );
  }
  toDOM(view: EditorView) {
    const wrapper = document.createElement("span");
    this.hooks.mount(wrapper, this.photo, view);
    return wrapper;
  }
  ignoreEvent(event: Event) {
    // Let the editor's history bindings work with a selected attachment.
    return !(
      event instanceof KeyboardEvent &&
      event.type === "keydown" &&
      (event.ctrlKey || event.metaKey) &&
      !event.altKey &&
      !event.isComposing &&
      /^[zy]$/i.test(event.key)
    );
  }
  updateDOM(node: HTMLSpanElement, view: EditorView, previous: this) {
    // Preserve the focused control while the width changes or is undone.
    if (
      previous.photo.url !== this.photo.url ||
      previous.photo.alt !== this.photo.alt
    )
      return false;
    this.hooks.mount(node, this.photo, view);
    return true;
  }
  destroy(node: HTMLSpanElement) {
    this.hooks.unmount(node);
  }
}

// The editor only mounts visible widgets. Resolve the whole note on demand,
// keeping separate occurrences even if the attachment URL is the same.
export function documentPhotos(
  view: EditorView,
  element: HTMLElement,
  resolve: ResolveImage,
): Gallery {
  const pos = view.posAtDOM(element);
  const source = view.state.doc.toString();
  const images: Photo[] = [];
  let start = -1;
  markdownLanguage.parser.parse(source).iterate({
    enter({ name, from, to }) {
      if (name !== "Image") return;
      const match = imagePattern.exec(source.slice(from, to));
      const url = match && resolve(match[2]);
      if (match && typeof url === "string" && url) {
        if (from === pos) start = images.length;
        images.push({ url, alt: match[1] });
      }
      return false;
    },
  });
  return { images, start };
}

class Figure extends WidgetType {
  constructor(
    readonly url: string,
    readonly alt: string,
    readonly link: DrawingLink,
  ) {
    super();
  }
  eq(other: Figure) {
    return (
      this.url === other.url &&
      this.alt === other.alt &&
      this.link?.label === other.link?.label &&
      this.link?.open === other.link?.open
    );
  }
  toDOM(view: EditorView) {
    const img = document.createElement("img");
    img.src = this.url;
    img.alt = this.alt;
    img.className = styles.figure;
    img.onload = () => view.requestMeasure();
    const button = document.createElement("button");
    button.type = "button";
    button.className = styles.drawing;
    button.setAttribute("aria-label", this.link.label);
    button.title = this.link.label;
    button.onclick = this.link.open;
    button.append(img);
    return button;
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
};
function decorate(
  view: EditorView,
  resolve: ResolveImage,
  hooks: PhotoHooks,
  link?: (path: string) => string | undefined,
) {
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
      if (name === "Table") return false;
      if (name === "FencedCode" || name === "CodeBlock") {
        // Keep the content in CodeMirror so selections, edits and undo stay native.
        const first = state.doc.lineAt(a).number;
        const last = state.doc.lineAt(b).number;
        const fences = node.getChildren("CodeMark");
        const start = state.doc.lineAt(Math.max(a, from)).number;
        const end = state.doc.lineAt(Math.min(b, to)).number;
        for (let i = start; i <= end; i++) {
          const line = state.doc.line(i);
          const classes = [styles.blockCode];
          if (i === first) classes.push(styles.blockStart);
          if (i === last) classes.push(styles.blockEnd);
          const fence = fences.find(
            (mark) => mark.from >= line.from && mark.to <= line.to,
          );
          if (fence && !selected(line.from, line.to)) {
            hide(fence.from, fence.to);
            classes.push(styles.fence);
            if (!node.getChild("CodeInfo") || i !== first)
              classes.push(styles.emptyFence);
          }
          ranges.push(
            Decoration.line({ class: classes.join(" ") }).range(line.from),
          );
        }
        return false;
      }
      if (name.startsWith("ATXHeading") || name.startsWith("SetextHeading")) {
        ranges.push(
          Decoration.line({
            class: styles.heading + " " + styles["level" + name.slice(-1)],
          }).range(state.doc.lineAt(a).from),
        );
      }
      if (Object.hasOwn(marks, name))
        ranges.push(Decoration.mark({ class: marks[name] }).range(a, b));
      if (name === "Link" && !selected(a, b)) {
        const url = node.getChild("URL");
        const href = url && link?.(state.sliceDoc(url.from, url.to));
        if (typeof href === "string")
          ranges.push(
            Decoration.mark({ tagName: "a", attributes: { href } }).range(a, b),
          );
      }
      if (name === "Image") {
        const match = imagePattern.exec(state.sliceDoc(a, b));
        if (match) {
          const asset = resolve(match[2]);
          if (typeof asset === "string" && asset) {
            const { width, end, canResize } = widthAt(view, b);
            ranges.push(
              Decoration.replace({
                widget: new Attachment(
                  { url: asset, alt: match[1], width, canResize },
                  hooks,
                ),
              }).range(a, end),
            );
          } else if (
            asset &&
            typeof asset !== "string" &&
            asset.previewURL &&
            !selected(a, b)
          ) {
            ranges.push(
              Decoration.replace({
                widget: new Figure(asset.previewURL, match[1], asset),
              }).range(a, b),
            );
          }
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
export function livePreview(
  resolve: ResolveImage,
  hooks: PhotoHooks,
  link?: (path: string) => string | undefined,
) {
  return ViewPlugin.fromClass(
    class {
      decorations;
      constructor(view: EditorView) {
        this.decorations = decorate(view, resolve, hooks, link);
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
          this.decorations = decorate(update.view, resolve, hooks, link);
        }
      }
    },
    {
      decorations: (p) => p.decorations,
      provide: (plugin) =>
        EditorView.atomicRanges.of(
          (view) =>
            view.plugin(plugin)?.decorations.update({
              filter: (_a, _b, d) => d.spec.widget instanceof Attachment,
            }) ?? Decoration.none,
        ),
    },
  );
}
