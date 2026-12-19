import { firstLineTitle } from "./noteTitle";
import { useIntl } from "react-intl";
import { useText } from "./i18n";
import { Settings } from "./Settings";
import { useEffect, useRef, useState } from "react";
import { convertToExcalidrawElements } from "@excalidraw/excalidraw";
import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";
import Papa from "papaparse";

import { Library } from "./Library";
import { Note, NoteTools, CompareVersions } from "./Note";
import { Drawing, InsertSource, DrawingTools } from "./Drawing";
import { SignIn } from "./SignIn";

import {
  keyOf,
  type LibraryProps,
  type DocumentItem,
  type Scope,
  type SaveState,
} from "./types";
import { docs, folders, markdown, csv } from "./fixtures";
import { diagram, thumbnail } from "./scene.fixture";

export type Demo = {
  settingsOpen?: boolean;
  compareOpen?: boolean;
  initial?: SaveState;
  editing?: boolean;
  status?: LibraryProps["status"];
  drawing?: boolean;
  empty?: boolean;
  query?: string;
  insert?: boolean;
  theme?: "light" | "dark";
  pane?: "page" | "nav" | "list";
};
export function Workspace({
  settingsOpen,
  compareOpen,
  initial = "saved",
  editing = false,
  status,
  drawing,
  empty,
  query = "",
  insert = false,
  theme,
  pane,
}: Demo) {
  const t = useText(),
    intl = useIntl();
  const [settings, showSettings] = useState(!!settingsOpen);
  const [timeZone, setZone] = useState(
    Intl.DateTimeFormat()
      .resolvedOptions()
      .timeZone.replace(/^UTC$/, "Etc/UTC"),
  );
  const [items, setItems] = useState(empty ? [] : docs);
  const [groups, setGroups] = useState(folders);
  const [scope, setScope] = useState<Scope>({ collection: "All documents" });
  const [search, find] = useState(query);
  const [load, setLoad] = useState(status);
  const [key, select] = useState(
    empty || status === "loading" || status === "error"
      ? ""
      : keyOf(docs[drawing ? 1 : 0]),
  );
  const item = items.find((d) => keyOf(d) === key);
  const [signedIn, login] = useState(true);
  const [drafts, setDrafts] = useState<Record<string, string>>({
    "note-7": markdown,
  });
  const [state, setState] = useState(initial);
  const [edit, setEdit] = useState(editing);
  const [compare, showCompare] = useState(!!compareOpen);
  const [image, setImage] = useState("");
  const [insertOpen, setInsert] = useState(insert);
  const api = useRef<ExcalidrawImperativeAPI | null>(null);
  const [scenes] = useState(
    () =>
      new Map<string, ReturnType<typeof diagram>>([
        ["drawing-7", diagram()],
        ["drawing-10", diagram(["Welcome", "Sign in", "Notebook"])],
      ]),
  );
  const [uploads] = useState(() => new Map<string, string>());
  useEffect(() => {
    let active = true;
    let url = "";
    thumbnail().then((src) => {
      if (active) {
        url = src;
        setImage(src);
      } else URL.revokeObjectURL(src);
    });
    return () => {
      active = false;
      URL.revokeObjectURL(url);
      uploads.forEach((u) => URL.revokeObjectURL(u));
    };
  }, [uploads]);
  useEffect(() => {
    if (state !== "editing" && state !== "saving") return;
    const id = setTimeout(
      () => setState(state === "editing" ? "saving" : "saved"),
      500,
    );
    return () => clearTimeout(id);
  }, [state, drafts]);
  function open(d: DocumentItem) {
    select(keyOf(d));
    setEdit(false);
    setState("saved");
  }
  const latest = markdown + "\n\nUse a separate queue for each account.";
  const source = drafts[key] ?? item?.snippet ?? "";
  function markEdited() {
    if (!["failed", "conflict"].includes(state)) setState("editing");
  }
  function update(value: string) {
    setDrafts((all) => ({ ...all, [key]: value }));
    setItems((all) =>
      all.map((d) =>
        keyOf(d) === key
          ? {
              ...d,
              snippet: value,
              title: d.autoTitle
                ? firstLineTitle(value) || t("library.untitled")
                : d.title,
            }
          : d,
      ),
    );
    markEdited();
  }
  if (!signedIn) return <SignIn onSubmit={() => login(true)} />;
  return (
    <>
      <Library
        onSettings={() => showSettings(true)}
        documents={items.map((d) => ({
          ...d,
          searchText: drafts[keyOf(d)],
          group:
            d.group === "Today"
              ? t("library.today")
              : d.group === "Yesterday"
                ? t("library.yesterday")
                : t("library.week"),
          date:
            d.date === "Just now"
              ? intl.formatRelativeTime(0, "second", { numeric: "auto" })
              : intl.formatDate(
                  d.date,
                  d.group === "Past 7 days"
                    ? { timeZone, month: "short", day: "numeric" }
                    : { timeZone, hour: "numeric", minute: "2-digit" },
                ),
        }))}
        folders={groups}
        scope={scope}
        selected={item}
        query={search}
        onSearch={find}
        onScope={setScope}
        onSelect={open}
        onRename={
          state === "readonly"
            ? undefined
            : (title) => {
                setItems((all) =>
                  all.map((d) =>
                    keyOf(d) === key ? { ...d, title, autoTitle: false } : d,
                  ),
                );
                markEdited();
              }
        }
        onSignOut={() => login(false)}
        username="Mira Patel"
        status={load}
        onRetry={() => {
          setLoad(undefined);
          open(docs[0]);
        }}
        startPane={pane ?? (query || !item ? "list" : "page")}
        onStar={(d) =>
          setItems((all) =>
            all.map((x) =>
              keyOf(x) === keyOf(d) ? { ...x, starred: !x.starred } : x,
            ),
          )
        }
        onCreate={(kind, title, folder) => {
          const group = kind === "folder" ? title : folder!.trim();
          if (!groups.includes(group)) setGroups([...groups, group]);
          setScope({ folder: group });
          find("");
          if (kind === "folder") {
            select("");
            return;
          }
          const doc = {
            kind,
            title: title || t("library.untitled"),
            autoTitle: kind === "note" && !title,
            folder: group,
            id: Date.now(),
            date: "Just now",
            group: "Today",
            snippet: "",
          };
          setItems([doc, ...items]);
          open(doc);
          setEdit(kind === "note");
        }}
        tools={
          item?.kind === "note" ? (
            <NoteTools
              editing={edit}
              state={state}
              onEdit={() => setEdit(!edit)}
            />
          ) : (
            <DrawingTools state={state} onInsert={() => setInsert(true)} />
          )
        }
      >
        {!item ? null : item.kind === "drawing" ? (
          <Drawing
            key={key}
            theme={theme}
            initialData={{
              elements: scenes.get(key) ?? [],
              scrollToContent: true,
              appState: {
                zoom: {
                  value: (window.innerWidth < 780 ? 0.44 : 0.82) as ReturnType<
                    ExcalidrawImperativeAPI["getAppState"]
                  >["zoom"]["value"],
                },
              },
            }}
            excalidrawAPI={(a) => {
              api.current = a;
            }}
            onChange={(elements) => {
              scenes.set(key, [...elements]);
            }}
          />
        ) : (
          <Note
            key={key}
            title={item.title}
            source={source}
            state={state}
            editing={edit}
            onEdit={() => setEdit(!edit)}
            created={intl.formatDate("2026-12-16T18:00:00Z", {
              timeZone,
              dateStyle: "medium",
            })}
            modified={intl.formatRelativeTime(-12, "minute", {
              style: "short",
            })}
            onChange={update}
            onRetry={() => setState("saving")}
            onCompare={() => showCompare(true)}
            figure={(src) =>
              src === "/drawings/7"
                ? {
                    label: "Sync architecture",
                    previewURL: image,
                    open: () => open(docs[1]),
                  }
                : undefined
            }
            onImage={(file) => {
              const src = "/api/attachments/" + Date.now();
              uploads.set(src, URL.createObjectURL(file));
              return src;
            }}
            resolveImage={(src) => uploads.get(src) ?? src}
          />
        )}
      </Library>
      {settings && (
        <Settings
          timeZone={timeZone}
          onSave={(zone) => {
            setZone(zone);
            showSettings(false);
          }}
          onClose={() => showSettings(false)}
        />
      )}
      {compare && (
        <CompareVersions
          draft={source}
          latest={latest}
          onClose={() => showCompare(false)}
          onKeep={() => {
            showCompare(false);
            setState("saving");
          }}
          onReload={() => {
            showCompare(false);
            update(latest);
            setEdit(false);
            setState("saved");
          }}
        />
      )}
      {insertOpen && (
        <InsertSource
          format="CSV"
          source={csv}
          onClose={() => setInsert(false)}
          onInsert={(format, value) => {
            const board = api.current;
            if (!board) return;
            const rows = Papa.parse<string[]>(value, {
              skipEmptyLines: true,
            }).data;
            const widths = rows[0].map((_, i) =>
              rows.reduce((max, row) => Math.max(max, row[i].length), 0),
            );
            const text = rows
              .map((r) => r.map((v, i) => v.padEnd(widths[i] + 3)).join(""))
              .join("\n");
            const elements = convertToExcalidrawElements([
              {
                type: "text",
                x: 80,
                y: 320,
                text,
                fontFamily: 3,
                customData: { format, source: value },
              },
            ]);
            board.updateScene({
              elements: [...board.getSceneElements(), ...elements],
            });
            board.scrollToContent();
            setInsert(false);
          }}
        />
      )}
    </>
  );
}
