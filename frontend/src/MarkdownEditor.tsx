import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Compartment, Transaction, type ChangeSet } from "@codemirror/state";
import { EditorView, keymap, placeholder } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import {
  Bold,
  Italic,
  Heading2,
  Code,
  List,
  ListChecks,
  Link2,
  ImagePlus,
} from "lucide-react";
import { IconButton } from "./Controls";
import { useText } from "./i18n";
import {
  livePreview,
  refreshPreview,
  type ResolveImage,
} from "./markdownPreview";
import styles from "./MarkdownEditor.module.css";

export interface EditorProps {
  source: string;
  onChange: (value: string) => void;
  onImage: (file: File) => string;
  resolve: ResolveImage;
  initialSourceMode?: boolean;
  renderDocument?: (body: ReactNode) => ReactNode;
}

// CodeMirror counts each line break as one position. Apply only changed
// spans to the original string so even mixed CRLF and LF survive editing.
function applyChanges(source: string, changes: ChangeSet) {
  const eol = source.match(/\r\n?|\n/)?.[0] ?? "\n";
  const pairs = source.matchAll(/\r\n/g);
  let next = pairs.next(),
    extra = 0;
  function offset(pos: number) {
    while (!next.done && next.value.index < pos + extra) {
      extra++;
      next = pairs.next();
    }
    return pos + extra;
  }
  let output = "",
    last = 0;
  changes.iterChanges((from, to, _start, _end, insert) => {
    output +=
      source.slice(last, offset(from)) +
      insert.sliceString(0, insert.length, eol);
    last = offset(to);
  });
  return output + source.slice(last);
}
function format(view: EditorView, start: string, end = "") {
  const { from, to } = view.state.selection.main;
  const selected = view.state.sliceDoc(from, to);
  view.dispatch({
    changes: { from, to, insert: start + selected + end },
    selection: {
      anchor: from + start.length,
      head: from + start.length + selected.length,
    },
    userEvent: "input",
    scrollIntoView: true,
  });
  view.focus();
}
function insertImage(
  view: EditorView,
  file: File,
  onImage: EditorProps["onImage"],
) {
  const name = file.name.replace(/[\[\]\\\r\n]/g, " ");
  view.dispatch(
    view.state.replaceSelection("![" + name + "](" + onImage(file) + ")"),
  );
  view.focus();
}
export function MarkdownEditor(props: EditorProps) {
  const t = useText();
  const [raw, setRaw] = useState(!!props.initialSourceMode);
  const host = useRef<HTMLDivElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const editor = useRef<EditorView | null>(null);
  const mode = useRef(new Compartment());
  const current = useRef(props);
  const value = useRef(props.source);
  const label = t(raw ? "note.source" : "note.editor");
  const hint = t("note.start");
  useLayoutEffect(() => {
    current.current = props;
  });
  useLayoutEffect(() => {
    const view = new EditorView({
      parent: host.current!,
      doc: value.current,
      extensions: [
        markdown({ base: markdownLanguage }),
        history(),
        EditorView.lineWrapping,
        mode.current.of([]),
        keymap.of([
          {
            key: "Mod-b",
            run: (v) => {
              format(v, "**", "**");
              return true;
            },
          },
          {
            key: "Mod-i",
            run: (v) => {
              format(v, "*", "*");
              return true;
            },
          },
          ...defaultKeymap,
          ...historyKeymap,
        ]),
        EditorView.domEventHandlers({
          paste(e, v) {
            const image = e.clipboardData?.files[0];
            if (!image?.type.startsWith("image/")) return false;
            insertImage(v, image, current.current.onImage);
            return true;
          },
        }),
        EditorView.updateListener.of((update) => {
          if (
            !update.docChanged ||
            update.transactions.some((tr) => tr.isUserEvent("external"))
          )
            return;
          value.current = value.current.includes("\r")
            ? applyChanges(value.current, update.changes)
            : update.state.doc.toString();
          current.current.onChange(value.current);
        }),
      ],
    });
    editor.current = view;
    return () => {
      view.destroy();
      editor.current = null;
    };
  }, []);
  useLayoutEffect(() => {
    const view = editor.current!;
    if (value.current === props.source) return;
    value.current = props.source;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: value.current },
      userEvent: "external",
      annotations: Transaction.addToHistory.of(false),
    });
  }, [props.source]);
  useLayoutEffect(() => {
    const view = editor.current!;
    view.dispatch({
      effects: mode.current.reconfigure([
        EditorView.contentAttributes.of({ "aria-label": label }),
        placeholder(hint),
        raw ? [] : livePreview((path) => current.current.resolve(path)),
      ]),
    });
  }, [raw, label, hint]);
  useLayoutEffect(() => {
    if (!raw) editor.current!.dispatch({ effects: refreshPreview.of(null) });
  }, [props.resolve, raw]);
  const buttons = [
    [t("note.heading"), Heading2, "## ", ""],
    [t("note.bold"), Bold, "**", "**"],
    [t("note.italic"), Italic, "*", "*"],
    [t("note.code"), Code, "`", "`"],
    [t("note.bullets"), List, "- ", ""],
    [t("note.tasks"), ListChecks, "- [ ] ", ""],
    [t("note.link"), Link2, "[", "](https://)"],
  ] as const;
  const body = <div ref={host} className={raw ? styles.source : styles.live} />;
  return (
    <>
      <div role="group" className={styles.format} aria-label={t("note.format")}>
        <div className={styles.tools}>
          {buttons.map(([name, Icon, a, b]) => (
            <IconButton
              label={name}
              key={name}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => format(editor.current!, a, b)}
            >
              <Icon />
            </IconButton>
          ))}
          <IconButton
            label={t("note.image")}
            onClick={() => file.current?.click()}
          >
            <ImagePlus />
          </IconButton>
          <input
            type="file"
            hidden
            accept="image/*"
            ref={file}
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) insertImage(editor.current!, f, props.onImage);
              e.target.value = "";
            }}
          />
        </div>
        <button
          className={styles.toggle}
          type="button"
          onClick={() => {
            setRaw(!raw);
            editor.current?.focus();
          }}
        >
          {t(raw ? "note.visual" : "note.raw")}
        </button>
      </div>
      {props.renderDocument ? props.renderDocument(body) : body}
    </>
  );
}
