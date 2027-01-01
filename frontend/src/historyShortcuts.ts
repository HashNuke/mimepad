const apple = /Mac|iPhone|iPad/.test(navigator.platform);

export const historyShortcuts = {
  undo: apple
    ? { hint: "⌘Z", keys: "Meta+Z" }
    : { hint: "Ctrl+Z", keys: "Control+Z" },
  redo: apple
    ? { hint: "⌘⇧Z", keys: "Meta+Shift+Z" }
    : { hint: "Ctrl+Shift+Z", keys: "Control+Shift+Z Control+Y" },
};

export function historyAction(event: KeyboardEvent) {
  if (
    event.defaultPrevented ||
    event.isComposing ||
    event.altKey ||
    (apple ? !event.metaKey || event.ctrlKey : !event.ctrlKey || event.metaKey)
  )
    return;
  // Some keyboards report lowercase z even with Shift held. Match the
  // modifier explicitly so Redo never consumes another undo step.
  // Prefer the layout's letter (including QWERTZ) and keep the physical
  // shortcut available on layouts that produce non-Latin characters.
  const key = /^[a-z]$/i.test(event.key)
    ? event.key.toLowerCase()
    : event.code === "KeyZ"
      ? "z"
      : event.code === "KeyY"
        ? "y"
        : "";
  if (key === "z") return event.shiftKey ? "redo" : "undo";
  if (!apple && !event.shiftKey && key === "y") return "redo";
}
