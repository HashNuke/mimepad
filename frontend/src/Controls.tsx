import {
  useEffect,
  useRef,
  type PropsWithChildren,
  type ComponentProps,
} from "react";
import {
  X,
  LoaderCircle,
  CloudCheck,
  AlertCircle,
  LockKeyhole,
} from "lucide-react";
import type { SaveState } from "./types";
export function Brand() {
  return (
    <span className="brand">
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
export function Modal({
  title,
  onClose,
  children,
}: PropsWithChildren<{ title: string; onClose: () => void }>) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const el = ref.current!;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
    >
      <div className="row">
        <h2>{title}</h2>
        <IconButton label="Close" onClick={onClose}>
          <X />
        </IconButton>
      </div>
      {children}
    </dialog>
  );
}
const labels = {
  saved: "Saved",
  editing: "Unsaved",
  saving: "Saving…",
  failed: "Save failed",
  conflict: "Changes detected",
  readonly: "Read only",
};
export function SaveStatus({ state }: { state: SaveState }) {
  const Glyph =
    state === "saving"
      ? LoaderCircle
      : state === "readonly"
        ? LockKeyhole
        : state === "failed" || state === "conflict"
          ? AlertCircle
          : CloudCheck;
  return (
    <span role="status" className={"status " + state}>
      <Glyph />
      {labels[state]}
    </span>
  );
}
