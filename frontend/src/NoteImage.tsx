import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, Copy, Maximize2, RotateCcw } from "lucide-react";
import { IconButton } from "./Controls";
import {
  DownloadImage,
  ImageViewer,
  type Gallery,
  type Photo,
} from "./ImageViewer";
import { useText } from "./i18n";
import styles from "./NoteImage.module.css";

type Props = {
  image: Photo & { width?: number };
  onResize?: (width?: number) => void;
  gallery?: () => Gallery;
  onDismiss?: () => void;
  onMeasure?: () => void;
};

function copyPixels(img: HTMLImageElement) {
  if (!navigator.clipboard?.write || typeof ClipboardItem === "undefined")
    throw new Error();
  // Start the clipboard write during the gesture even if decoding is pending.
  const blob = img.decode().then(
    () =>
      new Promise<Blob>((resolve, reject) => {
        const canvas = document.createElement("canvas");
        canvas.width = img.naturalWidth;
        canvas.height = img.naturalHeight;
        canvas.getContext("2d")!.drawImage(img, 0, 0);
        canvas.toBlob((result) => (result ? resolve(result) : reject()));
      }),
  );
  return navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
}

function articleGallery(img: HTMLImageElement) {
  const list = Array.from(
    img.closest("article")!.querySelectorAll<HTMLElement>("[data-note-photo]"),
  );
  return {
    images: list.map((el) => ({
      url: el.dataset.notePhoto!,
      alt: el.dataset.description!,
    })),
    start: list.indexOf(img),
  };
}

export function NoteImage({
  image,
  gallery,
  onDismiss,
  onMeasure,
  onResize,
}: Props) {
  const t = useText();
  const button = useRef<HTMLButtonElement>(null);
  const photo = useRef<HTMLImageElement>(null);
  const [selected, select] = useState(false);
  const [viewer, open] = useState<Gallery>();
  const [preview, size] = useState<number>();
  const width = preview ?? image.width;
  const [bounds, measure] = useState({ width: 0, height: 0, max: 0 });
  const [copy, setCopy] = useState<"idle" | "pending" | "done" | "error">(
    "idle",
  );
  const copyRequest = useRef(0);
  function deselect() {
    copyRequest.current++;
    select(false);
    setCopy("idle");
  }
  const [failed, fail] = useState(false);
  const [attempt, retry] = useState(0);
  const dragging = useRef<{
    start: number;
    x: number;
    next?: number;
    direction: number;
  } | null>(null);
  const [resizing, resize] = useState(false);
  const title = image.alt || t("photo.image");
  const min = Math.min(bounds.max, 32);
  const setWidth = (w: number) => {
    const next = Math.round(Math.min(bounds.max, Math.max(min, w)));
    if (!next) return;
    if (dragging.current) {
      dragging.current.next = next;
      size(next);
    } else onResize?.(next);
  };
  useLayoutEffect(() => {
    const el = button.current;
    if (!el) return;
    const container =
      el.closest(".cm-line") ?? el.parentElement!.parentElement!;
    const updateSize = () =>
      measure({
        width: el.offsetWidth,
        height: el.offsetHeight,
        max: container.clientWidth,
      });
    updateSize();
    const observer = new ResizeObserver(() => {
      updateSize();
      onMeasure?.();
    });
    observer.observe(el);
    observer.observe(container);
    return () => observer.disconnect();
  }, [onMeasure, failed]);
  useLayoutEffect(() => {
    if (!selected) return;
    const outside = (e: Event) => {
      if (
        !viewer &&
        !button.current?.parentElement?.contains(e.target as Node)
      ) {
        deselect();
      }
    };
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("focusin", outside, true);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("focusin", outside, true);
    };
  }, [selected, viewer]);
  function display() {
    const img = photo.current!;
    const slides =
      gallery?.() ??
      (img.closest("article")
        ? articleGallery(img)
        : { images: [image], start: 0 });
    if (slides.start >= 0) open(slides);
  }
  async function copyNow() {
    if (copy === "pending") return;
    const request = ++copyRequest.current;
    setCopy("pending");
    try {
      await copyPixels(photo.current!);
      if (request === copyRequest.current) setCopy("done");
    } catch {
      if (request === copyRequest.current) setCopy("error");
    }
  }
  function finish(cancel: boolean) {
    const drag = dragging.current;
    if (!drag) return;
    dragging.current = null;
    resize(false);
    size(undefined);
    if (!cancel && drag.next !== undefined && drag.next !== drag.start)
      onResize?.(drag.next);
  }
  if (failed)
    return (
      <span
        className={styles.failed}
        role="alert"
        data-note-photo={image.url}
        data-description={image.alt}
      >
        {title} · {t("photo.error")}{" "}
        <button
          type="button"
          className="outline"
          onClick={() => {
            retry(attempt + 1);
            fail(false);
          }}
        >
          {t("shared.retry")}
        </button>
      </span>
    );
  return (
    <span
      className={styles.frame}
      data-selected={selected}
      data-small={bounds.width < 184}
      data-short={bounds.height < 80}
      contentEditable={false}
      onKeyDown={(e) => {
        if (viewer) return;
        if (
          (e.metaKey || e.ctrlKey) &&
          !e.shiftKey &&
          !e.altKey &&
          e.key.toLowerCase() === "c"
        ) {
          e.preventDefault();
          e.stopPropagation();
          void copyNow();
        } else if (e.key === "Escape") {
          e.stopPropagation();
          e.preventDefault();
          if (dragging.current) finish(true);
          else {
            deselect();
            button.current?.blur();
            onDismiss?.();
          }
        }
      }}
    >
      <button
        className={styles.photo}
        ref={button}
        type="button"
        aria-pressed={selected}
        onFocus={() => select(true)}
        onClick={(e) => {
          button.current?.focus({ preventScroll: true });
          select(true);
          if (!e.detail) display();
        }}
        onDoubleClick={display}
      >
        <img
          key={attempt}
          data-note-photo={image.url}
          data-description={image.alt}
          ref={photo}
          src={image.url}
          alt={title}
          draggable={false}
          style={width ? { width, maxHeight: "none" } : undefined}
          onError={() => fail(true)}
          onLoad={onMeasure}
        />
      </button>
      {selected && (
        <>
          {!resizing && (
            <span className={styles.tools}>
              {onResize && width !== undefined && (
                <IconButton
                  label={t("photo.reset")}
                  onClick={() => {
                    onResize(undefined);
                    button.current?.focus();
                  }}
                >
                  <RotateCcw />
                </IconButton>
              )}
              <IconButton
                label={t("photo.copy")}
                aria-disabled={copy === "pending"}
                aria-busy={copy === "pending"}
                onClick={() => void copyNow()}
              >
                {copy === "done" ? <Check /> : <Copy />}
              </IconButton>
              <DownloadImage image={image} />
              <IconButton label={t("photo.full")} onClick={display}>
                <Maximize2 />
              </IconButton>
            </span>
          )}
          {copy === "done" && (
            <span className="sr" role="status">
              {t("photo.copied")}
            </span>
          )}
          {copy === "error" && (
            <span className={styles.notice} role="alert">
              {t("photo.denied")}
            </span>
          )}
          {onResize && (
            <>
              {["nw", "ne", "sw", "se"].map((corner) => (
                <span
                  key={corner}
                  className={styles.handle}
                  data-corner={corner}
                  role={corner === "se" ? "slider" : undefined}
                  aria-label={corner === "se" ? t("photo.width") : undefined}
                  aria-valuemin={corner === "se" ? min : undefined}
                  aria-valuemax={corner === "se" ? bounds.max : undefined}
                  aria-valuenow={corner === "se" ? bounds.width : undefined}
                  aria-valuetext={
                    corner === "se"
                      ? t("photo.pixels", { width: bounds.width })
                      : undefined
                  }
                  tabIndex={corner === "se" ? 0 : undefined}
                  onPointerDown={(e) => {
                    if (e.button !== 0 || dragging.current) return;
                    e.preventDefault();
                    button.current?.focus({ preventScroll: true });
                    e.currentTarget.setPointerCapture(e.pointerId);
                    dragging.current = {
                      start: bounds.width,
                      x: e.clientX,
                      direction: corner.endsWith("w") ? -1 : 1,
                    };
                    resize(true);
                  }}
                  onPointerMove={(e) => {
                    const drag = dragging.current;
                    if (
                      !drag ||
                      !e.currentTarget.hasPointerCapture(e.pointerId)
                    )
                      return;
                    setWidth(
                      drag.start + drag.direction * (e.clientX - drag.x),
                    );
                  }}
                  onPointerUp={() => finish(false)}
                  onPointerCancel={() => finish(true)}
                  onLostPointerCapture={() => finish(true)}
                  onKeyDown={(e) => {
                    if (e.key === "Home") setWidth(min);
                    else if (e.key === "End") setWidth(bounds.max);
                    else if (
                      [
                        "ArrowLeft",
                        "ArrowRight",
                        "ArrowUp",
                        "ArrowDown",
                      ].includes(e.key)
                    )
                      setWidth(
                        (button.current?.offsetWidth ?? bounds.width) +
                          (e.key === "ArrowLeft" || e.key === "ArrowDown"
                            ? -16
                            : 16),
                      );
                    else return;
                    e.preventDefault();
                    e.stopPropagation();
                  }}
                />
              ))}
              <span className={styles.size}>
                {bounds.width} × {bounds.height}
              </span>
            </>
          )}
        </>
      )}
      {viewer &&
        createPortal(
          <ImageViewer
            {...viewer}
            onClose={() => {
              open(undefined);
              button.current?.focus({ preventScroll: true });
            }}
          />,
          button.current!.closest(".mp")!,
        )}
    </span>
  );
}
