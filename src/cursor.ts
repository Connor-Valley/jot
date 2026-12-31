import { EditorView } from "@codemirror/view";

/** The text field that had the cursor when the window was left. */
let left: HTMLElement | null = null;

/**
 * Takes the cursor out of its text field while the window is inactive or hidden.
 * macOS 27 puts Siri's writing panel on a field that still has it, and when Jot comes
 * forward again, that hidden panel gets the keyboard instead of the window.
 */
export function restCursor() {
  window.addEventListener("blur", () => {
    const field = document.activeElement as HTMLElement | null;
    if (!field?.matches("input, textarea, [contenteditable=true]")) return;
    left = field;
    field.blur();
  });
  window.addEventListener("focus", () => {
    const field = left;
    left = null;
    if (!field?.isConnected || document.activeElement !== document.body) return;
    // The notes editor puts the cursor back where it was.
    (EditorView.findFromDOM(field) ?? field).focus();
  });
}

/** Leaves the text field for good, also if the window is only coming forward now. */
export function dropCursor() {
  left = null;
  (document.activeElement as HTMLElement | null)?.blur();
}
