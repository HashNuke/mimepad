import { useEffect, useId, useRef, useState } from "react";
import { Info } from "lucide-react";
import s from "./DetailTip.module.css";
import {
  autoUpdate,
  flip,
  shift,
  size,
  useFloating,
} from "@floating-ui/react-dom";
export function DetailTip({
  label,
  detail,
  dateTime,
  triggerContent,
}: {
  label: string;
  detail: React.ReactNode;
  dateTime?: string;
  triggerContent?: React.ReactNode;
}) {
  const id = useId();
  const [hover, setHover] = useState(false),
    [focus, setFocus] = useState(false);
  const { refs, floatingStyles } = useFloating({
    placement: "top",
    middleware: [
      flip({ crossAxis: false }),
      shift({ padding: 8 }),
      size({
        padding: 8,
        apply({ availableHeight, elements }) {
          elements.floating.style.maxHeight =
            Math.max(0, availableHeight) + "px";
        },
      }),
    ],
    whileElementsMounted: autoUpdate,
  });
  const closeTimer = useRef<number>(undefined);
  const open = hover || focus;
  useEffect(() => {
    if (!open) return;
    function dismiss(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setFocus(false);
        setHover(false);
      }
    }
    document.addEventListener("keydown", dismiss);
    return () => {
      document.removeEventListener("keydown", dismiss);
      window.clearTimeout(closeTimer.current);
    };
  }, [open]);
  function onPointerEnter(e: React.PointerEvent) {
    window.clearTimeout(closeTimer.current);
    if (e.pointerType !== "touch") setHover(true);
  }
  function onPointerLeave() {
    window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => setHover(false), 150);
  }
  const trigger = {
    ref: refs.setReference,
    "aria-describedby": open ? id : undefined,
    onPointerEnter,
    onPointerLeave,
    onFocus: () => setFocus(true),
    onBlur: () => setFocus(false),
    onKeyDown: (event: React.KeyboardEvent) => {
      const tip = refs.floating.current;
      if (!tip || tip.scrollHeight <= tip.clientHeight) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        tip.scrollTop += event.key === "ArrowDown" ? 40 : -40;
      }
    },
  };
  return (
    <>
      {dateTime ? (
        <time {...trigger} dateTime={dateTime} tabIndex={0}>
          {label}
        </time>
      ) : (
        <button
          {...trigger}
          type="button"
          className={triggerContent ? s.custom : s.info}
          aria-label={label}
          onClick={(e) => {
            e.currentTarget.focus({ preventScroll: true });
            setFocus(true);
          }}
        >
          {triggerContent ?? <Info aria-hidden />}
        </button>
      )}
      {open && (
        <span
          ref={refs.setFloating}
          style={floatingStyles}
          id={id}
          role="tooltip"
          onPointerEnter={onPointerEnter}
          onPointerLeave={onPointerLeave}
          className={s.tip}
        >
          {detail}
        </span>
      )}
    </>
  );
}
