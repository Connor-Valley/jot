// CodeMirror setup for item notes. Everything here only styles the text: what's
// stored is always exactly what was typed or pasted.

import { history, indentWithTab, insertNewlineKeepIndent, redo, standardKeymap, undo } from "@codemirror/commands";
import { json } from "@codemirror/lang-json";
import {
  deleteMarkupBackward,
  insertNewlineContinueMarkupCommand,
  markdown,
} from "@codemirror/lang-markdown";
import { HighlightStyle, indentUnit, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { EditorState, Prec, type Extension, type Range } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  placeholder,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { styleTags, tags as t } from "@lezer/highlight";
import { Autolink, Strikethrough, TaskList } from "@lezer/markdown";

const notesMarkdown = markdown({
  codeLanguages: languages,
  // A block without a language is usually pasted JSON.
  defaultCodeLanguage: json(),
  addKeymap: false,
  completeHTMLTags: false,
  pasteURLAsLink: false,
  extensions: [
    Autolink,
    Strikethrough,
    TaskList,
    {
      // Quick notes trip over these: indented lines would turn into code, and a
      // "-" under a line would turn that line into a heading.
      remove: ["IndentedCode", "SetextHeading", "HTMLBlock", "HTMLTag"],
      // JSON arrays outside a code block parse as links, so brackets stay plain.
      props: [styleTags({ "Link/LinkMark": t.bracket })],
    },
  ],
});

const highlighting = HighlightStyle.define([
  { tag: t.heading1, fontSize: "1.35em", fontWeight: "700" },
  { tag: t.heading2, fontSize: "1.2em", fontWeight: "700" },
  { tag: [t.heading3, t.heading4, t.heading5, t.heading6], fontWeight: "700" },
  { tag: t.strong, fontWeight: "700" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strikethrough, textDecoration: "line-through" },
  { tag: t.monospace, fontFamily: "var(--mono)", fontSize: "0.93em" },
  { tag: t.url, color: "var(--link)", textDecoration: "underline" },
  { tag: [t.processingInstruction, t.contentSeparator, t.labelName, t.quote, t.comment], color: "var(--muted)" },
  { tag: [t.propertyName, t.attributeName, t.definition(t.variableName)], color: "var(--code-name)" },
  { tag: [t.string, t.special(t.string), t.regexp], color: "var(--code-string)" },
  { tag: [t.number, t.bool, t.null, t.atom], color: "var(--code-value)" },
  { tag: [t.keyword, t.tagName, t.typeName], color: "var(--code-keyword)" },
]);

class Checkbox extends WidgetType {
  constructor(readonly checked: boolean) {
    super();
  }
  eq(other: Checkbox) {
    return other.checked === this.checked;
  }
  toDOM(view: EditorView) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = this.checked;
    box.tabIndex = -1;
    box.setAttribute("aria-label", "Done");
    // Leaves the cursor and focus where they were.
    box.addEventListener("mousedown", (e) => e.preventDefault());
    box.addEventListener("click", (e) => {
      e.preventDefault();
      const from = view.posAtDOM(box) + 1;
      const insert = this.checked ? " " : "x";
      view.dispatch({ changes: { from, to: from + 1, insert }, userEvent: "input" });
    });
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

const codeLine = Decoration.line({ class: "cm-code" });
const doneLine = Decoration.line({ class: "cm-done" });

function decorate(view: EditorView): DecorationSet {
  const { state } = view;
  const found: Range<Decoration>[] = [];
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter(node) {
        if (node.name === "FencedCode") {
          const end = Math.min(node.to, to);
          for (let pos = Math.max(node.from, from); pos <= end; ) {
            const line = state.doc.lineAt(pos);
            found.push(codeLine.range(line.from));
            pos = line.to + 1;
          }
          return false;
        }
        if (node.name === "TaskMarker") {
          const checked = state.sliceDoc(node.from + 1, node.from + 2) !== " ";
          if (checked) found.push(doneLine.range(state.doc.lineAt(node.from).from));
          // Shown as text while the cursor is in it, so it can be edited.
          const editing =
            view.hasFocus && state.selection.ranges.some((r) => r.from <= node.to && r.to >= node.from);
          if (!editing) {
            found.push(Decoration.replace({ widget: new Checkbox(checked) }).range(node.from, node.to));
          }
        }
      },
    });
  }
  return Decoration.set(found, true);
}

const decorations = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = decorate(view);
    }
    update(update: ViewUpdate) {
      if (
        update.docChanged ||
        update.viewportChanged ||
        update.selectionSet ||
        update.focusChanged ||
        syntaxTree(update.startState) !== syntaxTree(update.state)
      ) {
        this.decorations = decorate(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

/** CodeMirror copies or cuts the whole line when nothing is selected. Other fields do nothing. */
const ignoreEmptyCopy = (_: ClipboardEvent, view: EditorView) =>
  view.state.selection.ranges.every((r) => r.empty);

const extensions: Extension = [
  // Keeps any line ending already in a note. Pasted ones become "\n", as in any text field.
  EditorState.lineSeparator.of("\n"),
  EditorView.clipboardInputFilter.of((text) => text.replace(/\r\n?/g, "\n")),
  history(),
  // Cmd+Enter is deliberately not bound here: App.vue completes the item with it.
  keymap.of([
    { key: "Enter", run: insertNewlineContinueMarkupCommand({ nonTightLists: false }) },
    { key: "Enter", run: insertNewlineKeepIndent, shift: insertNewlineKeepIndent },
    { key: "Backspace", run: deleteMarkupBackward },
    { key: "Mod-z", run: undo, shift: redo, preventDefault: true },
    indentWithTab,
    ...standardKeymap,
  ]),
  indentUnit.of("    "),
  notesMarkdown,
  syntaxHighlighting(highlighting),
  decorations,
  placeholder("Notes"),
  EditorView.lineWrapping,
  EditorView.contentAttributes.of({ "aria-label": "Notes" }),
  Prec.highest(EditorView.domEventHandlers({ copy: ignoreEmptyCopy, cut: ignoreEmptyCopy })),
];

export function createEditor(parent: HTMLElement, text: string, onChange: (text: string) => void) {
  return new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      extensions: [
        extensions,
        EditorView.updateListener.of((update) => {
          if (update.docChanged) onChange(update.state.sliceDoc());
        }),
      ],
    }),
  });
}
