import { historyAction } from "./historyShortcuts";
import { editorIndent } from "./editorIndent";
import { tablePreview } from "./markdownTables";
import { Menu } from "@base-ui/react/menu";
import { createPortal } from "react-dom";
import {
  useContext,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { Compartment, Transaction, type ChangeSet } from "@codemirror/state";
import { EditorView, keymap, placeholder } from "@codemirror/view";
import {
  defaultKeymap,
  deleteToLineEnd,
  history,
  historyKeymap,
  redo,
  redoDepth,
  undo,
  undoDepth,
} from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import {
  CodeXml,
  Bold,
  Italic,
  Heading,
  ChevronDown,
  Check,
  Code,
  List,
  ListChecks,
  Link2,
  ImagePlus,
} from "lucide-react";
import {
  HistoryControls,
  IconButton,
  DocumentActionSlot,
  Skeleton,
} from "./Controls";
import { changeList, editLink, formatKeys } from "./editorFormat";
import { useText } from "./i18n";
import {
  livePreview,
  documentPhotos,
  resizePhoto,
  type InlinePhoto,
  refreshPreview,
  type ResolveImage,
} from "./markdownPreview";
import { NoteImage } from "./NoteImage";
import styles from "./MarkdownEditor.module.css";

export interface EditorProps {
  source: string;
  onChange: (value: string) => void;
  onImage: (file: File) => string | Promise<string>;
  link?: (path: string) => string | undefined;
  resolve: ResolveImage;
  initialSourceMode?: boolean;
  toolbarEnd?: ReactNode;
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
function headingPrefix(text: string) {
  return /^ {0,3}(#{1,6})(?=\s|$)/.exec(text)?.[1] ?? "";
}
function changeHeading(view: EditorView, level: number) {
  const { doc, selection } = view.state;
  const { from, to } = selection.main;
  const last = doc.lineAt(to > from ? to - 1 : to).number;
  const changes = [];
  for (let i = doc.lineAt(from).number; i <= last; i++) {
    const line = doc.line(i);
    if (line.length === 0 && from !== to) continue;
    const indent = /^ {0,3}/.exec(line.text)![0].length;
    const old = headingPrefix(line.text);
    const len =
      old.length +
      Number(!!old && /[ \t]/.test(line.text[indent + old.length] ?? ""));
    changes.push({
      from: line.from + indent,
      to: line.from + indent + len,
      insert: level ? "#".repeat(level) + " " : "",
    });
  }
  const first = changes[0];
  const cursor =
    selection.main.empty && first && from <= first.to
      ? { anchor: first.from + first.insert.length }
      : undefined;
  view.dispatch({
    changes,
    selection: cursor,
    userEvent: "input",
    scrollIntoView: true,
  });
  view.focus();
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
export function MarkdownEditor(props: EditorProps) {
  const t = useText();
  const [raw, setRaw] = useState(!!props.initialSourceMode);
  const toolbar = useRef<HTMLDivElement>(null);
  const [level, setLevel] = useState(0);
  const [canUndo, setCanUndo] = useState(false);
  const [canRedo, setCanRedo] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const editor = useRef<EditorView | null>(null);
  const [upload, setUpload] = useState<"idle" | "pending" | "failed">("idle");
  const pending = useRef<{ pos: number } | null>(null);
  const retry = useRef<{ file: File; pos: number } | null>(null);
  async function insertImage(
    view: EditorView,
    file: File,
    pos = view.state.selection.main.head,
  ) {
    if (pending.current) return;
    retry.current = null;
    const request = { pos, file };
    pending.current = request;
    setUpload("pending");
    try {
      const url = await current.current.onImage(file);
      if (pending.current !== request) return;
      const name = file.name.replace(/[\[\]\\\r\n]/g, " ");
      const insert = "![" + name + "](" + url + ")";
      const from = request.pos;
      const cursor = view.state.selection.main.head;
      view.dispatch({
        changes: { from, insert },
        selection:
          cursor === from ? { anchor: from + insert.length } : undefined,
        userEvent: "input",
      });
      setUpload("idle");
    } catch {
      if (pending.current === request) {
        retry.current = request;
        setUpload("failed");
      }
    } finally {
      if (pending.current === request) pending.current = null;
    }
  }
  const [images, setImages] = useState<
    {
      node: HTMLSpanElement;
      photo: InlinePhoto;
      view: EditorView;
      key: number;
    }[]
  >([]);
  const serial = useRef(0);
  const mode = useRef(new Compartment());
  const historySlot = useRef(new Compartment());
  const current = useRef(props);
  const value = useRef(props.source);
  const label = t(raw ? "note.source" : "note.editor");
  const hint = t("note.start");
  useLayoutEffect(() => {
    current.current = props;
  });
  useLayoutEffect(() => {
    function ownsHistory(view: EditorView, target: EventTarget | null) {
      const doc = view.dom.ownerDocument;
      if (
        !(target instanceof HTMLElement) ||
        doc.querySelector('dialog[open], [role="menu"]') ||
        !view.dom.getClientRects().length
      )
        return false;
      // Include non-editable widgets and blank space on the page. Other
      // editors, text fields and library controls own their own shortcuts.
      if (
        view.dom.contains(target) ||
        target === doc.body ||
        target === doc.documentElement
      )
        return true;
      if (
        target.isContentEditable ||
        target.closest('input, textarea, select, [role="textbox"]')
      )
        return false;
      return (
        toolbar.current?.contains(target) ||
        view.dom.closest("main")?.contains(target)
      );
    }

    const view = new EditorView({
      parent: host.current!,
      doc: value.current,
      extensions: [
        markdown({ base: markdownLanguage }),
        // The browser can target the last edit after focus has moved. Filter
        // native history events before CodeMirror's own beforeinput handler.
        EditorView.domEventHandlers({
          beforeinput(event, view) {
            return (
              (event.inputType === "historyUndo" ||
                event.inputType === "historyRedo") &&
              !ownsHistory(view, view.dom.ownerDocument.activeElement)
            );
          },
        }),
        historySlot.current.of(history()),
        editorIndent,
        EditorView.lineWrapping,
        formatKeys(changeHeading),
        mode.current.of([]),
        keymap.of([
          { key: "Ctrl-k", run: deleteToLineEnd, preventDefault: true },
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
          // Selection history stays in the writing surface. The open note
          // handles undo and redo for edits, including its inline widgets.
          ...historyKeymap.filter(({ run }) => run !== undo && run !== redo),
        ]),
        EditorView.domEventHandlers({
          paste(e, v) {
            const image = e.clipboardData?.files[0];
            if (!image?.type.startsWith("image/")) return false;
            void insertImage(v, image);
            return true;
          },
        }),
        EditorView.updateListener.of((update) => {
          setCanUndo(undoDepth(update.state) > 0);
          setCanRedo(redoDepth(update.state) > 0);
          if (
            !update.docChanged ||
            update.transactions.some((tr) => tr.isUserEvent("external"))
          )
            return;
          const anchor = pending.current ?? retry.current;
          if (anchor) anchor.pos = update.changes.mapPos(anchor.pos, -1);
          value.current = value.current.includes("\r")
            ? applyChanges(value.current, update.changes)
            : update.state.doc.toString();
          current.current.onChange(value.current);
        }),
      ],
    });
    editor.current = view;
    const doc = view.dom.ownerDocument;
    function noteHistory(event: KeyboardEvent) {
      const action = historyAction(event);
      if (!action || !ownsHistory(view, event.target)) return;
      event.preventDefault();
      if (action === "undo") undo(view);
      else redo(view);
    }
    doc.addEventListener("keydown", noteHistory);
    if (!value.current) view.focus();
    return () => {
      doc.removeEventListener("keydown", noteHistory);
      pending.current = null;
      view.destroy();
      editor.current = null;
    };
  }, []);
  useLayoutEffect(() => {
    const view = editor.current!;
    if (value.current === props.source) return;
    pending.current = null;
    retry.current = null;
    setUpload("idle");
    value.current = props.source;
    // A replacement draft starts a fresh history. Mapping previous deletions
    // through the replacement could insert discarded text into the new version.
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: value.current },
      effects: historySlot.current.reconfigure([]),
      userEvent: "external",
      annotations: Transaction.addToHistory.of(false),
    });
    view.dispatch({ effects: historySlot.current.reconfigure(history()) });
  }, [props.source]);
  useLayoutEffect(() => {
    const view = editor.current!;
    view.dispatch({
      effects: mode.current.reconfigure([
        EditorView.contentAttributes.of({ "aria-label": label }),
        placeholder(hint),
        raw
          ? []
          : [
              tablePreview(view.hasFocus),
              livePreview(
                (path) => current.current.resolve(path),
                {
                  mount(node, photo, view) {
                    const item = { node, photo, view, key: serial.current++ };
                    setImages((old) => {
                      const index = old.findIndex(
                        (entry) => entry.node === node,
                      );
                      if (index < 0) return [...old, item];
                      return old.map((entry) =>
                        entry.node === node ? { ...entry, photo } : entry,
                      );
                    });
                  },
                  unmount(node) {
                    setImages((old) =>
                      old.filter((item) => item.node !== node),
                    );
                  },
                },
                (path) => current.current.link?.(path),
              ),
            ],
      ]),
    });
  }, [raw, label, hint]);
  useLayoutEffect(() => {
    if (!raw) editor.current!.dispatch({ effects: refreshPreview.of(null) });
  }, [props.resolve, raw]);
  const slot = useContext(DocumentActionSlot);
  const sourceToggle = (
    <IconButton
      className={"icon " + styles.toggle}
      label={t(raw ? "note.visual" : "note.raw")}
      aria-pressed={raw}
      onClick={() => {
        setRaw(!raw);
        editor.current?.focus();
      }}
    >
      <CodeXml />
    </IconButton>
  );
  function applyHistory(command: typeof undo) {
    const view = editor.current!;
    command(view);
    view.focus();
  }
  const buttons = [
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
      <div
        ref={toolbar}
        role="group"
        className={styles.format}
        aria-label={t("note.format")}
      >
        <div className={styles.tools}>
          <HistoryControls
            onUndo={canUndo ? () => applyHistory(undo) : undefined}
            onRedo={canRedo ? () => applyHistory(redo) : undefined}
          />
          <span className={styles.divider} aria-hidden />
          <Menu.Root
            modal={false}
            onOpenChange={(open) => {
              if (open && editor.current) {
                const { doc, selection } = editor.current.state;
                setLevel(
                  headingPrefix(doc.lineAt(selection.main.from).text).length,
                );
              }
            }}
          >
            <Menu.Trigger
              aria-label={t("note.heading")}
              title={t("note.heading")}
              className={styles.headingButton}
            >
              <Heading />
              <ChevronDown />
            </Menu.Trigger>
            <Menu.Portal container={toolbar}>
              <Menu.Positioner
                positionMethod="fixed"
                align="start"
                sideOffset={5}
                className={styles.position}
              >
                <Menu.Popup
                  className={styles.menu}
                  finalFocus={() => editor.current?.contentDOM}
                >
                  {[0, 1, 2, 3, 4, 5, 6].map((n) => (
                    <Menu.Item
                      className={styles.option}
                      key={n}
                      onClick={() => changeHeading(editor.current!, n)}
                    >
                      <span aria-hidden>{n ? "H" + n : "¶"}</span>
                      {n ? t("note.level", { level: n }) : t("note.paragraph")}
                      {n === level && <Check />}
                    </Menu.Item>
                  ))}
                </Menu.Popup>
              </Menu.Positioner>
            </Menu.Portal>
          </Menu.Root>
          {buttons.map(([name, Icon, a, b]) => (
            <IconButton
              label={name}
              key={name}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                if (Icon === List || Icon === ListChecks)
                  changeList(
                    editor.current!,
                    Icon === List ? "bullet" : "task",
                  );
                else if (Icon === Link2) editLink(editor.current!);
                else format(editor.current!, a, b);
              }}
            >
              <Icon />
            </IconButton>
          ))}
          <IconButton
            label={t("note.image")}
            disabled={upload === "pending"}
            aria-busy={upload === "pending"}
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
              if (f) void insertImage(editor.current!, f);
              e.target.value = "";
            }}
          />
        </div>
        {slot ? createPortal(sourceToggle, slot) : sourceToggle}
        {props.toolbarEnd}
      </div>
      {upload === "pending" && <Skeleton label={t("note.uploading")} />}
      {upload === "failed" && (
        <span role="alert" className={styles.failed}>
          {t("note.failedUpload")}{" "}
          <button
            type="button"
            className="outline"
            onClick={() => {
              const target = retry.current;
              if (target)
                void insertImage(editor.current!, target.file, target.pos);
            }}
          >
            {t("shared.retry")}
          </button>
        </span>
      )}
      {props.renderDocument ? props.renderDocument(body) : body}
      {images.map(({ node, photo, view, key }) =>
        createPortal(
          <NoteImage
            image={photo}
            gallery={() => documentPhotos(view, node, current.current.resolve)}
            onResize={
              photo.canResize
                ? (width) => resizePhoto(view, node, width)
                : undefined
            }
            onDismiss={() => {
              view.dispatch({ selection: { anchor: view.posAtDOM(node) } });
              view.focus();
            }}
            onMeasure={() => view.requestMeasure()}
          />,
          node,
          key,
        ),
      )}
    </>
  );
}
