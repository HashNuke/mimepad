import { Drawing } from "./drawings";
import { trailMap } from "./scene.fixture";
import { useEffect, useRef, useState } from "react";
import { FolderLock, FilePlus2 } from "lucide-react";
import { useText } from "./i18n";
import {
  CreateSecretFolder,
  SecretLeaveDialog,
  RemoveSecretFolder,
  SecretAccess,
  type LockState,
} from "./SecretAccess";
import {
  SecretFolder,
  SecretRows,
  type Scan,
  type SecretDocument,
} from "./SecretFolder";
import type { LibraryPanel } from "./Library";
import type { SaveState, TrashEntry } from "./types";

const sample: SecretDocument[] = [
  {
    id: 1,
    title: "First light",
    body: "I reached the footbridge before sunrise. The whole lake was still, except for two grebes by the reeds.\n\n## Next visit\n\n- Bring the small sketchbook\n- Try the east trail at dawn\n- Check the water level by the bridge",
  },
  {
    id: 6,
    kind: "drawing",
    title: "Trail map",
    body: "",
  },
  {
    id: 2,
    title: "Sketchbook ideas",
    body: "Three small studies of the lake, each from the same bench at a different hour.",
  },
  {
    id: 3,
    title: "A weekend by the coast",
    body: "Take the early train. Leave the afternoon free for a walk.",
  },
  {
    id: 4,
    title: "Seeds for spring",
    body: "Sweet peas along the fence and thyme by the steps.",
  },
];
const extra: SecretDocument[] = [
  { id: 7, title: "Winter walk", body: "Snow tracks on the path." },
  { id: 8, title: "May garden", body: "The beans have sprouted." },
];
const latest = "A pair of grebes crossed the lake just before sunrise.";
const scans: Scan[] = [
  "scanning",
  "changed",
  "cancelled",
  "offline",
  "complete",
];
const locks: LockState[] = [
  "locked",
  "unlocking",
  "wrong",
  "relocked",
  "draft",
  "hidden",
  "unavailable",
];
export type SecretScene =
  | LockState
  | Scan
  | "drawing"
  | "files"
  | "fileError"
  | "longList"
  | "paging"
  | "pageError"
  | "prompt"
  | "browse"
  | "create"
  | "createError"
  | "creating"
  | "verify"
  | "verifyError"
  | "remove"
  | "reading"
  | "empty"
  | "titles"
  | "body"
  | "error"
  | "saving"
  | "failed"
  | "unsafe"
  | "conflict"
  | "compare"
  | "preview"
  | "delete"
  | "trash"
  | "none"
  | "leave";
function deleted(
  note: SecretDocument,
  folder: string,
  daysRemaining = 31,
): TrashEntry {
  return {
    kind: "document",
    id: String(note.id),
    folder,
    color: "violet",
    daysRemaining,
    documents: [
      {
        id: note.id,
        title: note.title,
        kind: note.kind ?? "note",
        folder,
        snippet: "",
        date: "",
        group: "",
      },
    ],
  };
}
// Storybook simulates outcomes with sample data. No authentication or storage.
export function useSecretDemo(
  initial?: SecretScene,
  theme?: "light" | "dark",
):
  | (LibraryPanel & { locked: boolean; save: SaveState; dismiss: () => void })
  | undefined {
  const t = useText();
  const [scene, set] = useState<SecretScene>(
    initial === "longList" ||
      initial === "prompt" ||
      initial === "paging" ||
      initial === "pageError"
      ? "locked"
      : (initial ?? "browse"),
  );
  const [prompt, ask] = useState(
    initial === "wrong" || initial === "unlocking" || initial === "prompt",
  );
  const [paging, more] = useState<"more" | "loading" | "error" | "end">(
    initial === "paging"
      ? "loading"
      : initial === "pageError"
        ? "error"
        : "more",
  );
  const labels = useRef(
    new Map([
      [1, "Field journal"],
      [2, "Garden plans"],
    ]),
  );
  const [name, rename] = useState("Field journal");
  const [id, selectFolder] = useState(1);
  const [folders, setFolders] = useState([1, 2]);
  const [notes, update] = useState<SecretDocument[]>(
    initial === "empty"
      ? []
      : [
          ...sample,
          ...(initial === "longList"
            ? Array.from({ length: 45 }, (_, i) => ({
                id: i + 10,
                title: "Sketch " + (i + 6),
                body: "",
              }))
            : []),
          ...extra,
        ],
  );
  const [trash, move] = useState<SecretDocument[]>([
    { id: 5, title: "River walk", body: "The path by the lake is open again." },
  ]);
  const [draft, setDraft] = useState<SecretDocument>();
  // Only synthetic fixture data lives here. The app must retain sealed drafts only.
  const held = useRef(new Map<number, SecretDocument>());
  const [selected, select] = useState(
    initial === "drawing" || initial === "files" || initial === "fileError"
      ? 6
      : 1,
  );
  const [query, change] = useState(
    initial === "none"
      ? "alpine"
      : scans.includes(initial as Scan)
        ? "lake"
        : "",
  );
  const [save, status] = useState<SaveState>(
    initial === "failed" || initial === "leave" || initial === "unsafe"
      ? "failed"
      : initial === "saving"
        ? "saving"
        : initial === "conflict" || initial === "compare"
          ? "conflict"
          : "saved",
  );
  const timer = useRef<number>(undefined);
  const write = useRef<number>(undefined);
  const deferred = useRef<() => void>(() => reset("browse"));
  const [leaving, guard] = useState(initial === "leave");
  const [scan, setScan] = useState<Scan | undefined>(
    initial === "none"
      ? "complete"
      : scans.includes(initial as Scan)
        ? (initial as Scan)
        : undefined,
  );
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      clearTimeout(write.current);
    },
    [],
  );
  if (!initial) return;
  const later = (callback: () => void) => {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(callback, 550);
  };
  const create = ["create", "createError", "creating"].includes(scene);
  const remove = ["verify", "verifyError", "remove"].includes(scene);
  const active = scene !== "browse" && !create;
  const locked = locks.includes(scene as LockState) || remove;
  const open = active && !locked;
  const label = name;
  const note =
    draft?.id === selected ? draft : notes.find((n) => n.id === selected);
  function reset(next: SecretScene) {
    clearTimeout(timer.current);
    clearTimeout(write.current);
    ask(false);
    setScan(undefined);
    change("");
    status("saved");
    set(next);
  }
  const proceed = (next: () => void) => {
    if (save === "failed" || save === "conflict") {
      deferred.current = next;
      guard(true);
    } else next();
  };
  const leave = (next: () => void) =>
    proceed(() => {
      reset("browse");
      next();
    });
  const add = (kind: "drawing" | "note" = "note") => {
    const id =
      Math.max(8, ...notes.map((n) => n.id), ...trash.map((n) => n.id)) + 1;
    update([{ id, kind, title: "", body: "" }, ...notes]);
    select(id);
    reset("reading");
  };
  const results = notes
    .filter(
      (n) =>
        !query ||
        [n.title, n.kind === "drawing" ? "" : n.body].some((x) =>
          x.toLowerCase().includes(query.trim().toLowerCase()),
        ),
    )
    .map((n) => ({
      id: n.id,
      kind: n.kind,
      title: n.title,
      excerpt: query ? n.body : undefined,
    }));
  const commit = (value: SecretDocument) => {
    update((current) => current.map((n) => (n.id === value.id ? value : n)));
    setDraft(undefined);
  };
  const retry = () => {
    if (draft) commit(draft);
    status("saving");
    set("reading");
    clearTimeout(write.current);
    write.current = window.setTimeout(() => status("saved"), 550);
  };
  const cancel = () => reset(remove ? "locked" : "browse");
  const edit = (value: SecretDocument) => {
    setScan(undefined);
    change("");
    clearTimeout(timer.current);
    if (save === "conflict" || scene === "unsafe" || save === "failed") {
      setDraft(value);
      return;
    }
    commit(value);
    retry();
  };
  return {
    active,
    locked,
    save,
    dismiss: () => {
      held.current.clear();
      setDraft(undefined);
      guard(false);
      reset("locked");
    },
    onLeave: leave,
    create: open
      ? {
          label: t("secret.newNote"),
          icon: <FilePlus2 />,
          onClick: () => proceed(() => add()),
          pane: "page",
        }
      : {
          label: t("secret.new"),
          icon: <FolderLock />,
          onClick: () => reset("create"),
          pane: "list",
        },
    rows: (show) => (
      <SecretRows
        folders={folders.map((key) => ({
          id: key,
          name: labels.current.get(key)!,
          unlocked: open && key === id,
        }))}
        active={active ? id : undefined}
        onDelete={(key) =>
          proceed(() => {
            if (key !== id) {
              rename(labels.current.get(key)!);
              update(key === 1 ? [...sample, ...extra] : []);
              move([]);
              select(1);
              more("more");
            }
            selectFolder(key);
            ask(false);
            reset("verify");
            show();
          })
        }
        onOpen={(key) =>
          proceed(() => {
            if (key !== id || !active) {
              setDraft(undefined);
              reset(held.current.has(key) ? "draft" : "locked");
              more("more");
              selectFolder(key);
              rename(labels.current.get(key)!);
              update(key === 1 ? [...sample, ...extra] : []);
              move([]);
              select(1);
            }
            show();
          })
        }
      />
    ),
    dialog: leaving ? (
      <SecretLeaveDialog
        conflict={save === "conflict"}
        onClose={() => guard(false)}
        onDiscard={() => {
          setDraft(undefined);
          guard(false);
          status("saved");
          deferred.current();
        }}
        onRetry={() => {
          guard(false);
          if (save === "conflict") {
            set("compare");
            return;
          }
          retry();
          later(deferred.current);
        }}
      />
    ) : create ? (
      <CreateSecretFolder
        state={
          scene === "creating"
            ? "pending"
            : scene === "createError"
              ? "error"
              : "ready"
        }
        onClose={cancel}
        onCreate={(value) => {
          set("creating");
          later(() => {
            const key = Math.max(0, ...folders) + 1;
            setFolders([...folders, key]);
            setDraft(undefined);
            selectFolder(key);
            labels.current.set(key, value);
            rename(value);
            update([]);
            move([]);
            set("empty");
          });
        }}
      />
    ) : remove ? (
      <RemoveSecretFolder
        key={String(scene === "remove")}
        name={label}
        verified={scene === "remove"}
        state={scene === "verifyError" ? "error" : "ready"}
        onClose={cancel}
        onVerify={() => set("remove")}
        onDelete={() => {
          held.current.delete(id);
          setDraft(undefined);
          setFolders(folders.filter((f) => f !== id));
          reset("browse");
        }}
      />
    ) : undefined,
    render: (nav) =>
      locked ? (
        <SecretAccess
          key={id}
          showFolders={nav.showFolders}
          documents={(id === 1 && paging !== "end"
            ? notes.slice(0, initial === "longList" ? 50 : 5)
            : notes
          ).map(({ id, title, kind }) => ({ id, title, kind }))}
          paging={id === 1 && notes.length > 5 ? paging : "end"}
          onMore={() => {
            more("end");
          }}
          onSelect={(key) => {
            select(key ?? 0);
            ask(true);
          }}
          selected={
            !remove && prompt
              ? notes.find((n) => n.id === selected)?.title || label
              : undefined
          }
          onCancel={() => {
            ask(false);
            reset(held.current.has(id) ? "draft" : "locked");
          }}
          name={label}
          state={remove ? "locked" : (scene as LockState)}
          onUnlock={() => {
            const retained = held.current.get(id);
            const recover = retained && (!selected || retained.id === selected);
            const retryDraft = recover || (!retained && scene === "draft");
            set("unlocking");
            later(() => {
              set(retryDraft ? "failed" : "reading");
              if (retryDraft) status("failed");
              if (recover) {
                select(retained.id);
                setDraft(retained);
                held.current.delete(id);
              }
              ask(false);
              if (recover || selected) nav.page();
              else nav.list();
            });
          }}
        />
      ) : (
        <SecretFolder
          key={scene === "compare" ? "compare" : selected}
          {...nav}
          name={name}
          onDrawing={() => proceed(() => add("drawing"))}
          board={
            note?.kind === "drawing" ? (
              <Drawing
                protectedContent
                theme={theme}
                initialData={note.id === 6 ? trailMap() : { elements: [] }}
                onLinkOpen={(_, event) => event.preventDefault()}
              />
            ) : undefined
          }
          notes={results}
          selected={note}
          query={query}
          save={save}
          unsafe={scene === "unsafe"}
          latest={note?.title + "\n" + latest}
          status={
            scene === "titles" ||
            scene === "body" ||
            scene === "error" ||
            scene === "files" ||
            scene === "fileError"
              ? scene
              : undefined
          }
          search={
            scan
              ? { state: scan, done: scan === "complete" ? 84 : 36, total: 84 }
              : undefined
          }
          onQuery={(q) => {
            change(q);
            setScan(q.trim() ? "scanning" : undefined);
            clearTimeout(timer.current);
            if (q.trim()) later(() => setScan("complete"));
          }}
          onCancel={() => {
            clearTimeout(timer.current);
            setScan("cancelled");
          }}
          onRestart={() => {
            setScan("scanning");
            later(() => setScan("complete"));
          }}
          onLock={() => {
            if (draft && scene !== "unsafe") held.current.set(id, draft);
            setDraft(undefined);
            reset(
              scene !== "unsafe" &&
                (save === "failed" || save === "conflict" || save === "saving")
                ? "draft"
                : "locked",
            );
          }}
          onSelect={(key) =>
            proceed(() => {
              select(key);
              if (!scan) reset("reading");
              const pending = held.current.get(id);
              if (pending?.id === key) {
                setDraft(pending);
                status("failed");
                held.current.delete(id);
              }
            })
          }
          onNew={() => proceed(() => add())}
          onEdit={edit}
          onRetry={retry}
          onKeep={retry}
          onReload={() => {
            const original = notes.find((n) => n.id === selected);
            if (original) commit({ ...original, body: latest });
            reset("reading");
          }}
          trash={trash.map((n) => deleted(n, name, n.id === 5 ? 18 : 31))}
          onDelete={(key) => {
            setDraft(undefined);
            const left = notes.filter((n) => n.id !== key);
            if (note) move([...trash, note]);
            update(left);
            select(left[0]?.id ?? 0);
            reset("reading");
          }}
          onRestore={(entry) => {
            setDraft(undefined);
            const doc = trash.find((n) => String(n.id) === entry.id);
            if (doc) {
              update([doc, ...notes]);
              select(doc.id);
              move(trash.filter((n) => n !== doc));
              reset("reading");
            }
          }}
          onPurge={(entry) =>
            move(trash.filter((n) => String(n.id) !== entry.id))
          }
          initialDialog={
            scene === "trash" || scene === "delete" || scene === "compare"
              ? scene
              : undefined
          }
          initialPreview={scene === "preview"}
        />
      ),
  };
}
