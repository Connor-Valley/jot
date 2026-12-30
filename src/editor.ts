// CodeMirror setup for item notes. Everything here only styles the text: what's
// stored is always exactly what was typed or pasted.

import { history, indentWithTab, insertNewlineKeepIndent, redo, standardKeymap, undo } from "@codemirror/commands";
import { json, jsonLanguage } from "@codemirror/lang-json";
import {
  deleteMarkupBackward,
  insertNewlineContinueMarkupCommand,
  markdown,
} from "@codemirror/lang-markdown";
import { HighlightStyle, indentUnit, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { EditorState, Prec, type Extension, type Range, type StateCommand } from "@codemirror/state";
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
import { IterMode, parseMixed, type SyntaxNode } from "@lezer/common";
import { styleTags, tags as t } from "@lezer/highlight";
import { Autolink, type MarkdownConfig, Strikethrough, TaskList } from "@lezer/markdown";

const JSON_START = /^\s*(\{\s*("|$)|\[\s*(["{]|$))/;

/** How many brackets a line of JSON leaves open, ignoring any inside strings. */
function openBrackets(line: string) {
  const code = line.replace(/"(\\.|[^"\\])*"/g, "");
  return (code.match(/[{[]/g)?.length ?? 0) - (code.match(/[}\]]/g)?.length ?? 0);
}

/**
 * JSON pasted without a code block is shown as code too. Read as markdown, hiding
 * the symbols would make a value such as "*a*" look different from what was pasted.
 */
const looseJson: MarkdownConfig = {
  defineNodes: [{ name: "LooseJson", block: true }],
  parseBlock: [
    {
      name: "LooseJson",
      before: "LinkReference",
      parse(cx, line) {
        if (cx.parentType().name !== "Document" || !JSON_START.test(line.text)) return false;
        const from = cx.lineStart;
        let to = from;
        let open = 0;
        do {
          open += openBrackets(line.text);
          to = cx.lineStart + line.text.length;
        } while (cx.nextLine() && open > 0);
        cx.addElement(cx.elt("LooseJson", from, to));
        return true;
      },
      endLeaf: (cx, line) => cx.parentType().name === "Document" && JSON_START.test(line.text),
    },
  ],
  wrap: parseMixed((node) => (node.name === "LooseJson" ? { parser: jsonLanguage.parser } : null)),
};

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
    looseJson,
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
  /** `offset` is how far the character between the brackets is from the widget's start. */
  constructor(
    readonly checked: boolean,
    readonly offset: number,
  ) {
    super();
  }
  eq(other: Checkbox) {
    return other.checked === this.checked && other.offset === this.offset;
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
      const from = view.posAtDOM(box) + this.offset;
      const insert = this.checked ? " " : "x";
      view.dispatch({ changes: { from, to: from + 1, insert }, userEvent: "input" });
    });
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

class Bullet extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const dot = document.createElement("span");
    dot.className = "cm-bullet";
    dot.textContent = "•";
    return dot;
  }
  ignoreEvent() {
    return false;
  }
}

const hidden = Decoration.replace({});
const bullet = Decoration.replace({ widget: new Bullet() });
const link = Decoration.mark({ class: "cm-link" });
const lineStyle = (name: string) => Decoration.line({ class: name });
const codeLine = lineStyle("cm-code");
const doneLine = lineStyle("cm-done");
const quoteLine = lineStyle("cm-quote");
const ruleLine = lineStyle("cm-rule");

/** Styles lines and hides markdown symbols, except the ones the cursor is at. */
function decorate(view: EditorView): DecorationSet {
  const { state } = view;
  const { doc } = state;
  const found: Range<Decoration>[] = [];

  const editing = (from: number, to: number) =>
    view.hasFocus && state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  const editingLine = (pos: number) => {
    const line = doc.lineAt(pos);
    return editing(line.from, line.to);
  };
  const styleLine = (style: Decoration, pos: number) => found.push(style.range(doc.lineAt(pos).from));
  const replace = (from: number, to: number, how = hidden) => {
    // A plugin may not hide line breaks.
    if (from < to && to <= doc.lineAt(from).to) found.push(how.range(from, to));
  };
  const hideMarks = (node: SyntaxNode, ...names: string[]) => {
    for (let child = node.firstChild; child; child = child.nextSibling) {
      if (names.includes(child.name)) replace(child.from, child.to);
    }
  };
  /** Hides a marker and the space after it. */
  const hidePrefix = (from: number, to: number) =>
    replace(from, doc.sliceString(to, to + 1) === " " ? to + 1 : to);

  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      // Keeps LooseJson visible here rather than the JSON tree inside it.
      mode: IterMode.IgnoreMounts,
      enter(ref) {
        const { name, node } = ref;
        switch (name) {
          case "FencedCode":
          case "LooseJson": {
            const end = Math.min(node.to, to);
            for (let pos = Math.max(node.from, from); pos <= end; pos = doc.lineAt(pos).to + 1) {
              styleLine(codeLine, pos);
            }
            if (name === "FencedCode" && !editing(node.from, node.to)) hideMarks(node, "CodeMark", "CodeInfo");
            return false;
          }
          case "Emphasis":
          case "StrongEmphasis":
          case "Strikethrough":
          case "InlineCode":
            if (!editing(node.from, node.to)) hideMarks(node, "EmphasisMark", "StrikethroughMark", "CodeMark");
            return;
          case "Link": {
            // Without an address it's just text in brackets.
            const [open, close] = node.getChildren("LinkMark");
            if (!node.getChild("URL") || !close || open.to === close.from) return;
            found.push(link.range(open.to, close.from));
            if (!editing(node.from, node.to)) {
              replace(open.from, open.to);
              replace(close.from, node.to);
            }
            return;
          }
          case "HeaderMark":
            if (editingLine(node.from)) return;
            // A closing "##" has its space in front.
            if (node.prevSibling) replace(node.from, node.to);
            else hidePrefix(node.from, node.to);
            return;
          case "QuoteMark":
            styleLine(quoteLine, node.from);
            if (!editingLine(node.from)) hidePrefix(node.from, node.to);
            return;
          case "HorizontalRule":
            if (editingLine(node.from)) return;
            styleLine(ruleLine, node.from);
            replace(node.from, node.to);
            return;
          case "ListItem": {
            const mark = node.getChild("ListMark");
            if (!mark) return;
            const isBullet = node.parent?.name === "BulletList";
            const box = node.getChild("Task")?.getChild("TaskMarker");
            if (!box) {
              if (isBullet && !editing(mark.from, mark.to)) replace(mark.from, mark.to, bullet);
              return;
            }
            const checked = doc.sliceString(box.from + 1, box.from + 2) !== " ";
            if (checked) styleLine(doneLine, box.from);
            if (editing(mark.from, box.to)) return;
            const start = isBullet ? mark.from : box.from;
            const widget = new Checkbox(checked, box.from + 1 - start);
            replace(start, box.to, Decoration.replace({ widget }));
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

const continueMarkup = insertNewlineContinueMarkupCommand({ nonTightLists: false });

/**
 * Continues a list or quote on the next line. CodeMirror adds a blank line as well
 * when the list already has one somewhere, which spreads the bullets out.
 */
const continueList: StateCommand = ({ state, dispatch }) =>
  continueMarkup({
    state,
    dispatch(tr) {
      const changes: { from: number; to: number; insert: string }[] = [];
      let removed = 0;
      tr.changes.iterChanges((from, to, _fromB, _toB, inserted) => {
        const text = inserted.toString();
        const insert = text.replace(/^\n[ \t>]*\n/, "\n");
        removed += text.length - insert.length;
        changes.push({ from, to, insert });
      });
      if (!removed) return dispatch(tr);
      dispatch(
        state.update({
          changes,
          selection: { anchor: tr.newSelection.main.head - removed },
          scrollIntoView: true,
          userEvent: "input",
        }),
      );
    },
  });

const extensions: Extension = [
  // Keeps any line ending already in a note. Pasted ones become "\n", as in any text field.
  EditorState.lineSeparator.of("\n"),
  EditorView.clipboardInputFilter.of((text) => text.replace(/\r\n?/g, "\n")),
  history(),
  // Cmd+Enter is deliberately not bound here: App.vue completes the item with it.
  keymap.of([
    { key: "Enter", run: continueList },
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
