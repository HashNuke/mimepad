import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, Copy, Maximize2 } from "lucide-react";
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
  image: Photo;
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

export function NoteImage({ image, gallery, onDismiss, onMeasure }: Props) {
  const t = useText();
  const button = useRef<HTMLButtonElement>(null);
  const photo = useRef<HTMLImageElement>(null);
  const [selected, select] = useState(false);
  const [viewer, open] = useState<Gallery>();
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
  const [small, setSmall] = useState(false);
  useLayoutEffect(() => {
    const el = button.current;
    if (!el) return;
    const measure = () => setSmall(el.offsetWidth < 184);
    const observer = new ResizeObserver(measure);
    measure();
    observer.observe(el);
    return () => observer.disconnect();
  }, [failed]);
  const title = image.alt || t("photo.image");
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
      data-small={small}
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

          deselect();
          button.current?.blur();
          onDismiss?.();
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
          onError={() => fail(true)}
          onLoad={onMeasure}
        />
      </button>
      {selected && (
        <>
          <span className={styles.tools}>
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
