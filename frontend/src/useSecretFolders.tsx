import { useLayoutEffect, useMemo, useReducer, useRef } from "react";
import { FilePlus2, FolderLock } from "lucide-react";
import { useText } from "./i18n";
import { Drawing, liveScene } from "./drawings";
import { SecretFolder, SecretRows } from "./SecretFolder";
import {
  CreateSecretFolder,
  SecretAccess,
  RemoveSecretFolder,
  SecretLeaveDialog,
} from "./SecretAccess";
import type { LibraryPanel } from "./Library";
import type { User } from "./api";
import { SecretSession, type HeldDrafts } from "./secretSession";
import type { Link } from "./secretClient";
type Options = {
  enabled: boolean;
  ws: string;
  base: string;
  user: User;
  initial?: Link;
  held: HeldDrafts;
  theme: "light" | "dark";
  error: () => void;
  enter: () => void;
  ordinary: () => Promise<boolean>;
};
export function useSecretFolders(options: Options) {
  const { enabled, ws, base, user, theme, initial } = options;
  const t = useText();
  const [, notify] = useReducer((x) => x + 1, 0);
  const ref = useRef(options);
  ref.current = options;
  const s = useMemo(
    () =>
      new SecretSession({
        ws,
        held: options.held,
        base,
        notify,
        timers: {
          idle: user.secretTimers.idle_minutes,
          hidden: user.secretTimers.hidden_minutes,
        },
        enter: () => ref.current.enter(),
        ordinary: () => ref.current.ordinary(),
        error: () => ref.current.error(),
      }),
    [ws, base, user.session],
  );
  useLayoutEffect(() => {
    if (enabled) return s.start(initial);
  }, [s, enabled, initial]);
  const name = s.folder?.name ?? "";
  const e = s.editor;
  const d = e?.current;
  const panel: LibraryPanel | undefined = !enabled
    ? undefined
    : {
        active: !!s.folder,
        hasRows: s.folders.length > 0,
        onLeave: (next) => void s.leave(next),
        create: s.unlocked
          ? {
              label: t("secret.newNote"),
              icon: <FilePlus2 />,
              pane: "page",
              onClick: () => void s.add("note"),
            }
          : {
              label: t("secret.new"),
              icon: <FolderLock />,
              pane: "list",
              onClick: () => s.create(),
            },
        rows: (show) => (
          <SecretRows
            folders={s.folders.map((f) => ({
              name: f.name,
              id: f.number,
              unlocked: s.unlocked && s.folder === f,
            }))}
            active={s.folder?.number}
            onOpen={(id) =>
              void s.selectFolder(
                s.folders.find((f) => f.number === id)!,
                show,
              )
            }
            onDelete={(id) =>
              void s.selectFolder(
                s.folders.find((f) => f.number === id)!,
                show,
                true,
              )
            }
          />
        ),
        dialog: s.leaving ? (
          <SecretLeaveDialog
            conflict={!!e?.conflict}
            onClose={() => s.leaving?.("cancel")}
            onRetry={() => s.leaving?.("retry")}
            onDiscard={() => s.leaving?.("discard")}
          />
        ) : s.dialog === "create" ? (
          <CreateSecretFolder
            state={s.submit}
            onClose={() => s.close()}
            onCreate={(name, password) => void s.submitForm(password, name)}
          />
        ) : s.dialog === "remove" ? (
          <RemoveSecretFolder
            state={s.submit}
            verified={!!s.token}
            name={name}
            onClose={() => s.close()}
            onVerify={(p) => void s.submitForm(p)}
            onDelete={() => void s.submitForm("")}
          />
        ) : null,
        render: (nav) => {
          s.list = nav.list;
          s.page = nav.page;
          if (!s.unlocked)
            return (
              <SecretAccess
                key={s.folder?.folder}
                name={name}
                timers={s.timers}
                state={s.lockState}
                showFolders={nav.showFolders}
                documents={s.docs}
                selected={
                  s.prompt
                    ? s.prompt.title ||
                      s.docs.find((m) => m.uid === s.prompt?.uid)?.title ||
                      name
                    : undefined
                }
                onSelect={(id) => s.ask(id)}
                onCancel={() => s.close()}
                onMore={s.more}
                paging={s.paging}
                onUnlock={(p) => void s.unlock(p)}
              />
            );
          return (
            <SecretFolder
              {...nav}
              name={name}
              timers={s.timers}
              notes={s.progress ? s.results : s.docs}
              paging={s.paging}
              onMore={s.more}
              selected={d ? { ...d.meta, body: d.body } : undefined}
              status={s.status}
              board={
                d?.scene && e ? (
                  <Drawing
                    key={s.key}
                    protectedContent
                    initialData={d.scene}
                    theme={theme}
                    onLinkOpen={(_, event) => event.preventDefault()}
                    onChange={(elements, state, files) => {
                      if (e !== s.editor || s.deleting) return;
                      const scene = liveScene(elements, state, files);
                      const sig = JSON.stringify([
                        scene.appState,
                        elements.map((el) => [
                          el.id,
                          el.version,
                          el.versionNonce,
                          el.isDeleted,
                        ]),
                        Object.keys(files),
                      ]);
                      const previous = e.signature;
                      e.signature = sig;
                      if (!previous || sig === previous) return;
                      s.cancelSearch();
                      e.edit(e.current.meta.title, "", scene);
                    }}
                  />
                ) : null
              }
              onDrawing={() => void s.add("drawing")}
              save={e?.status ?? "saved"}
              unsafe={e?.queue.unsafe}
              latest={
                e?.conflict
                  ? e.conflict.meta.title + "\n" + e.conflict.body
                  : undefined
              }
              search={s.progress}
              query={s.query}
              onQuery={(q) => s.search(q)}
              onCancel={() => s.cancelSearch(true)}
              onRestart={() => s.search(s.query)}
              onLock={() => s.lock()}
              onSelect={(id) => s.select(id)}
              onNew={() => void s.add("note")}
              onEdit={(n) => {
                if (e === s.editor && !s.deleting) {
                  s.cancelSearch();
                  e?.edit(n.title, n.body);
                }
              }}
              onRetry={() => s.retry()}
              onKeep={() => e?.keep()}
              onReload={() => s.reload()}
              trash={s.deleted}
              trashState={s.trashState}
              deleting={s.deleting}
              onTrash={() => void s.trash("list")}
              onDelete={() => void s.trash("trash")}
              onRestore={(entry) => void s.trash("restore", entry)}
              onPurge={(entry) => void s.trash("purge", entry)}
            />
          );
        },
      };
  return { session: s, panel };
}
