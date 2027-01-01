import styles from "./Controls.module.css";
import { historyShortcuts } from "./historyShortcuts";
import { useText } from "./i18n";
import {
  createContext,
  useState,
  useLayoutEffect,
  useRef,
  type PropsWithChildren,
  type ComponentProps,
} from "react";
import {
  X,
  Plug,
  LoaderCircle,
  CloudCheck,
  AlertCircle,
  LockKeyhole,
  Undo2,
  Redo2,
} from "lucide-react";
import type { SaveState } from "./types";
export function Brand() {
  return (
    <span className={styles.brand}>
      <svg
        aria-hidden="true"
        width="30"
        height="30"
        viewBox="0 0 32 32"
        fill="none"
      >
        <path d="M3 9Q3 6 6 5L22 1V22L6 27Q3 28 3 25Z" fill="#9875fa" />
        <path
          d="M6 9Q6 6 9 6H25Q29 6 29 10V25Q29 29 25 29H10Q6 29 6 25Z"
          fill="#6641da"
        />
        <path
          d="M11 22V13L17.5 19L24 13V22"
          stroke="white"
          strokeWidth="2.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
      MimePad
    </span>
  );
}
export function IconButton({
  label,
  ...props
}: ComponentProps<"button"> & { label: string }) {
  return (
    <button
      type="button"
      className="icon"
      aria-label={label}
      title={label}
      {...props}
    />
  );
}
export function HistoryControls({
  onUndo,
  onRedo,
}: {
  onUndo?: () => void;
  onRedo?: () => void;
}) {
  const t = useText();
  const { undo, redo } = historyShortcuts;
  return (
    <>
      <IconButton
        label={t("shared.undo")}
        title={`${t("shared.undo")} (${undo.hint})`}
        aria-keyshortcuts={undo.keys}
        disabled={!onUndo}
        onMouseDown={(e) => e.preventDefault()}
        onClick={onUndo}
      >
        <Undo2 />
      </IconButton>
      <IconButton
        label={t("shared.redo")}
        title={`${t("shared.redo")} (${redo.hint})`}
        aria-keyshortcuts={redo.keys}
        disabled={!onRedo}
        onMouseDown={(e) => e.preventDefault()}
        onClick={onRedo}
      >
        <Redo2 />
      </IconButton>
    </>
  );
}
export function Modal({
  title,
  onClose,
  children,
  className,
  actions,
  onKeyDown,
}: PropsWithChildren<{
  title: string;
  onClose: () => void;
  className?: string;
  actions?: React.ReactNode;
  onKeyDown?: React.KeyboardEventHandler<HTMLDialogElement>;
}>) {
  const t = useText();
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const el = ref.current!;
    const focusTarget =
      el.querySelector("[data-initial-focus]") ?? el.querySelector("h2");
    focusTarget?.setAttribute("autofocus", "");
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className={className}
      onKeyDown={onKeyDown}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
    >
      <div className="row">
        <h2 tabIndex={-1}>{title}</h2>
        {actions}
        <IconButton label={t("shared.close")} onClick={onClose}>
          <X />
        </IconButton>
      </div>
      {children}
    </dialog>
  );
}

export function SaveStatus({ state }: { state: SaveState }) {
  const t = useText();
  const Glyph =
    state === "saving"
      ? LoaderCircle
      : state === "readonly"
        ? LockKeyhole
        : state === "failed" || state === "conflict"
          ? AlertCircle
          : CloudCheck;
  return (
    <span
      role="status"
      className={
        "status " + state + (state === "saving" ? " " + styles.saving : "")
      }
    >
      <Glyph />
      {t(`shared.${state}`)}
    </span>
  );
}

export function Skeleton({
  label,
  rows = 1,
}: {
  label: string;
  rows?: number;
}) {
  return (
    <div role="status" aria-busy="true">
      <span className="sr">{label}</span>
      {Array.from({ length: rows }, (_, i) => (
        <div className={styles.skeleton} aria-hidden key={i} />
      ))}
    </div>
  );
}

export const DocumentActionSlot = createContext<HTMLElement | null>(null);

// The container supplies a local image URL, never the client's raw logo_uri.
export function ClientIcon({ src }: { src?: string }) {
  const [failed, setFailed] = useState<string>();
  const local =
    src &&
    (src.startsWith("data:image/") ||
      (URL.canParse(src, document.baseURI) &&
        new URL(src, document.baseURI).origin === location.origin));
  return (
    <span className={styles.clientIcon} aria-hidden>
      {local && failed !== src ? (
        <img
          src={src}
          width={28}
          height={28}
          alt=""
          onError={() => setFailed(src)}
        />
      ) : (
        <Plug />
      )}
    </span>
  );
}
