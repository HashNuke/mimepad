import { useRef, useState } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Download,
  Maximize,
  ZoomIn,
} from "lucide-react";
import { IconButton, Modal, Skeleton } from "./Controls";
import { useText } from "./i18n";
import styles from "./ImageViewer.module.css";

export type Photo = { url: string; alt: string };
export type Gallery = { images: Photo[]; start: number };

export function DownloadImage({ image }: { image: Photo }) {
  const t = useText();
  const label = t("photo.download");
  return (
    <a
      className={styles.download}
      title={label}
      aria-label={label}
      href={image.url}
      download={image.alt || t("photo.image")}
    >
      <Download />
    </a>
  );
}

export function ImageViewer({
  images,
  start,
  onClose,
}: Gallery & { onClose: () => void }) {
  const t = useText();
  const [index, show] = useState(start);
  const [actual, zoom] = useState(false);
  const [attempt, retry] = useState(0);
  const [status, setStatus] = useState<"loading" | "ready" | "failed">(
    "loading",
  );
  const stage = useRef<HTMLSpanElement>(null);
  const item = images[index];
  const title = item.alt || t("photo.image");
  function navigate(step: number) {
    const target = index + step;
    if (!images[target] || target === index) return;
    show(target);
    zoom(false);
    setStatus("loading");
    stage.current?.focus({ preventScroll: true });
  }
  return (
    <Modal
      title={title}
      onClose={onClose}
      className={styles.viewer}
      onKeyDown={(e) => {
        if (
          e.altKey ||
          e.ctrlKey ||
          e.metaKey ||
          e.shiftKey ||
          e.nativeEvent.isComposing
        )
          return;
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          onClose();
        }
        if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
          e.preventDefault();
          e.stopPropagation();
          navigate(e.key === "ArrowLeft" ? -1 : 1);
        }
      }}
      actions={
        <>
          <IconButton
            disabled={status !== "ready"}
            label={t(actual ? "photo.fit" : "photo.actual")}
            onClick={() => zoom(!actual)}
          >
            {actual ? <Maximize /> : <ZoomIn />}
          </IconButton>
          {item.url && status !== "failed" ? (
            <DownloadImage image={item} />
          ) : (
            <IconButton disabled label={t("photo.download")}>
              <Download />
            </IconButton>
          )}
        </>
      }
    >
      <span
        ref={stage}
        className={styles.stage}
        tabIndex={-1}
        aria-busy={status === "loading"}
      >
        {status === "loading" && (
          <span className={styles.placeholder}>
            <Skeleton label={t("photo.loading")} />
          </span>
        )}
        {status === "failed" ? (
          <span className={styles.failure}>
            <span role="alert">{t("photo.error")}</span>
            <button
              type="button"
              className="outline"
              onClick={() => {
                stage.current?.focus({ preventScroll: true });
                retry(attempt + 1);
                setStatus("loading");
              }}
            >
              {t("shared.retry")}
            </button>
          </span>
        ) : (
          <span
            className={styles.viewport}
            key={index + "-" + attempt}
            data-actual={actual}
          >
            {item.url && (
              <img
                src={item.url}
                alt={title}
                draggable={false}
                onLoad={() => setStatus("ready")}
                onError={() => setStatus("failed")}
              />
            )}
          </span>
        )}
      </span>
      {images.length > 1 && (
        <div className={styles.nav}>
          <IconButton
            label={t("photo.previous")}
            disabled={!index}
            onClick={() => navigate(-1)}
          >
            <ChevronLeft />
          </IconButton>
          <span role="status" aria-atomic="true">
            <span className="sr">{title}, </span>
            {t("photo.count", { current: index + 1, total: images.length })}
          </span>
          <IconButton
            label={t("photo.next")}
            disabled={index === images.length - 1}
            onClick={() => navigate(1)}
          >
            <ChevronRight />
          </IconButton>
        </div>
      )}
    </Modal>
  );
}
