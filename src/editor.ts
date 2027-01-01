// CodeMirror setup for item notes. Everything here only styles the text: what's
// stored is always exactly what was typed or pasted.

import {
  history,
  indentLess,
  indentMore,
  insertNewlineKeepIndent,
  redo,
  standardKeymap,
  undo,
} from "@codemirror/commands";
import { json, jsonLanguage } from "@codemirror/lang-json";
import {
  deleteMarkupBackward,
  insertNewlineContinueMarkupCommand,
  markdown,
} from "@codemirror/lang-markdown";
import { HighlightStyle, indentUnit, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import {
  type ChangeSpec,
  countColumn,
  EditorState,
  Prec,
  type Extension,
  type Line,
  type Range,
  type StateCommand,
} from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  layer,
  placeholder,
  RectangleMarker,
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
  { tag: t.heading1, fontSize: "1.35em", fontWeight: "800" },
  { tag: t.heading2, fontSize: "1.2em", fontWeight: "800" },
  { tag: [t.heading3, t.heading4, t.heading5, t.heading6], fontWeight: "800" },
  { tag: t.strong, fontWeight: "800" },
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

/** The address to open for a link as written, or null if it isn't one for a browser or mail app. */
function linkTarget(written: string) {
  const url = written.replace(/^<|>$/g, "").replace(/\\([!-/:-@[-`{-~])/g, "$1");
  if (/^(https?:\/\/|mailto:)/i.test(url)) return url;
  if (/^www\./i.test(url)) return `https://${url}`;
  return /^[^\s/:@]+@[^\s/:@]+$/.test(url) ? `mailto:${url}` : null;
}

function linkMark(written: string) {
  const url = linkTarget(written);
  return Decoration.mark({
    class: "cm-link",
    attributes: url ? { "data-url": url, title: url } : undefined,
  });
}

let ruler: CanvasRenderingContext2D | null = null;

/** How wide text is in the notes font. `createEditor` sets that. */
const textWidth = (text: string) => ruler!.measureText(text).width;

/** Leading whitespace with any tabs written as spaces. */
const asSpaces = (indent: string) => " ".repeat(countColumn(indent, 4));

// The checkbox's size and margin, and the bullet's width, in style.css.
const CHECKBOX_WIDTH = 26;
const BULLET_WIDTH = 16;

/** Lines up the wrapped part of a line with where its text starts. */
const hang = (width: number) =>
  Decoration.line({ class: "cm-hang", attributes: { style: `--hang: ${Math.min(width, 200).toFixed(2)}px` } });

const hidden = Decoration.replace({});
const bullet = Decoration.replace({ widget: new Bullet() });
/** The "-" itself, as wide as the bullet so the text doesn't move when the cursor gets there. */
const rawBullet = Decoration.mark({ class: "cm-bullet" });
/** Spaces or tabs at the start of a line, as wide as they should look. */
const indentOf = (width: number) =>
  Decoration.mark({ class: "cm-indent", attributes: { style: `width: ${width.toFixed(2)}px` } });
const lineStyle = (name: string) => Decoration.line({ class: name });
const codeLine = lineStyle("cm-code");
const doneLine = lineStyle("cm-done");
const quoteLine = lineStyle("cm-quote");
const ruleLine = lineStyle("cm-rule");
// These only set the space above a line.
const itemLine = lineStyle("cm-item");
const headingLine = lineStyle("cm-heading");
const blankLine = lineStyle("cm-blank");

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
  /** Lines whose wrapping is already taken care of. */
  const placed = new Set<number>();
  const code = new Set<number>();
  /** Where the text of each list item starts, by the item's own start. */
  const textStarts = new Map<number, number>();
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
              code.add(doc.lineAt(pos).from);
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
            const url = node.getChild("URL");
            if (!url || !close || open.to === close.from) return;
            found.push(linkMark(doc.sliceString(url.from, url.to)).range(open.to, close.from));
            // Right after the link doesn't count, so one that was just pasted looks finished.
            if (!editing(node.from, node.to - 1)) {
              replace(open.from, open.to);
              replace(close.from, node.to);
            }
            return;
          }
          case "URL":
            // The address of a [text](address) link is only for editing.
            if (node.parent?.name === "Link" || node.parent?.name === "Image") return;
            found.push(linkMark(doc.sliceString(node.from, node.to)).range(node.from, node.to));
            return;
          case "HeaderMark":
            if (!node.prevSibling) styleLine(headingLine, node.from);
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
            const markText = doc.sliceString(mark.from, mark.to);
            const line = doc.lineAt(mark.from);
            let before = doc.sliceString(line.from, mark.from);
            if (!editingLine(mark.from)) before = before.replace(/> ?/g, "");
            before = before.replace(/^[ \t]+/, asSpaces);
            // A nested item starts under the text of the one it's in.
            const outer = outerItem(node);
            const under = outer && !before.trim() ? textStarts.get(outer.from) : undefined;
            const indent = under ?? textWidth(before);
            /** `marker` is what's shown between the indent and the text. */
            const place = (marker: string, extra = 0) => {
              // In "- - text" the inner item starts on a line that's already placed.
              if (placed.has(line.from)) return;
              placed.add(line.from);
              const start = indent + textWidth(`${marker} `) + extra;
              textStarts.set(node.from, start);
              styleLine(itemLine, line.from);
              styleLine(hang(start), line.from);
              if (under !== undefined && mark.from > line.from) {
                found.push(indentOf(under).range(line.from, mark.from));
              }
            };
            if (!box) {
              if (!isBullet) return place(markText);
              if (editing(mark.from, mark.to)) found.push(rawBullet.range(mark.from, mark.to));
              else replace(mark.from, mark.to, bullet);
              return place("", BULLET_WIDTH);
            }
            const checked = doc.sliceString(box.from + 1, box.from + 2) !== " ";
            if (checked) styleLine(doneLine, box.from);
            if (editing(mark.from, box.to)) return place(doc.sliceString(mark.from, box.to));
            place(isBullet ? "" : `${markText} `, CHECKBOX_WIDTH);
            const start = isBullet ? mark.from : box.from;
            const widget = new Checkbox(checked, box.from + 1 - start);
            replace(start, box.to, Decoration.replace({ widget }));
          }
        }
      },
    });
    for (let pos = from; pos <= to; pos = doc.lineAt(pos).to + 1) {
      const line = doc.lineAt(pos);
      if (code.has(line.from)) continue;
      const indent = /^[ \t]*/.exec(line.text)![0];
      if (indent.length === line.length) styleLine(blankLine, line.from);
      if (!indent || placed.has(line.from)) continue;
      placed.add(line.from);
      let width = textWidth(asSpaces(indent));
      // More text of a list item lines up with the item's first line.
      for (let item = itemAt(state, line.from + indent.length, 1); item; item = outerItem(item)) {
        const start = textStarts.get(item.from);
        const mark = item.getChild("ListMark");
        if (start === undefined || !mark) break;
        const column = columnOf(doc.lineAt(item.from)) + mark.to - mark.from + 1;
        const extra = countColumn(indent, 4) - column;
        // Not in far enough for this one, so it looks like part of the one around it.
        if (extra < 0) continue;
        width = start + textWidth(" ".repeat(extra));
        break;
      }
      // A set width also keeps tab stops from moving with the hanging indent.
      found.push(indentOf(width).range(line.from, line.from + indent.length));
      if (indent.length < line.length) styleLine(hang(width), line.from);
    }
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

/**
 * The cursor. The browser's own is as tall as the line with the space around it, and this
 * one is only as tall as the text. CodeMirror's styles make it blink, and hide it without focus.
 */
const cursor = layer({
  above: true,
  class: "cm-cursorLayer",
  markers(view) {
    return view.state.selection.ranges.flatMap((range) => {
      if (!range.empty) return [];
      const { node } = view.domAtPos(range.head);
      const element = node instanceof HTMLElement ? node : node.parentElement!;
      const tallest = parseFloat(getComputedStyle(element).fontSize) * 1.25;
      return RectangleMarker.forRange(view, "cm-cursor", range).map(({ left, top, height }) => {
        // On an empty line it would be as tall as the line.
        const fitting = Math.min(height, tallest);
        return new RectangleMarker("cm-cursor", left, top + (height - fitting) / 2, null, fitting);
      });
    });
  },
  update(update, dom) {
    if (!update.docChanged && !update.selectionSet) return update.focusChanged;
    // Starts the blinking over, so it's in sight while it moves.
    dom.style.animationName = dom.style.animationName === "cm-blink" ? "cm-blink2" : "cm-blink";
    return true;
  },
});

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

/** The innermost list item around a position. */
function itemAt(state: EditorState, pos: number, side: -1 | 1 = -1) {
  let node: SyntaxNode | null = syntaxTree(state).resolveInner(pos, side);
  while (node && node.name !== "ListItem") node = node.parent;
  return node;
}

/** The list item that another one is in. */
function outerItem(item: SyntaxNode) {
  const outer = item.parent?.parent;
  return outer?.name === "ListItem" ? outer : null;
}

/** The item whose bullet or number is on this line. */
function itemOnLine(state: EditorState, line: Line) {
  const start = line.from + /^\s*/.exec(line.text)![0].length;
  const item = itemAt(state, start, 1);
  // A nested item itself starts earlier, inside its indent.
  return item?.getChild("ListMark")?.from === start ? item : null;
}

/** How far in a line's text or bullet is, in columns. */
const columnOf = (line: Line) => countColumn(/^\s*/.exec(line.text)![0], 4);

/** Changes that make numbered lists count up again after `moved` changed level. */
function renumber(state: EditorState, moved: SyntaxNode): ChangeSpec[] {
  const lists: SyntaxNode[] = [...moved.getChildren("OrderedList")];
  for (let node: SyntaxNode | null = moved; node; node = node.parent) {
    if (node.name === "OrderedList") lists.push(node);
  }
  const changes: ChangeSpec[] = [];
  for (const list of lists) {
    let next = 0;
    for (const item of list.getChildren("ListItem")) {
      const mark = item.getChild("ListMark")!;
      const number = state.sliceDoc(mark.from, mark.to - 1);
      // A list that the move created starts over. One that was there keeps its first number.
      if (!next) next = item.from < moved.from ? Number(number) : 1;
      if (number !== String(next)) changes.push({ from: mark.from, to: mark.to - 1, insert: String(next) });
      next++;
    }
  }
  return changes;
}

/**
 * Moves list items one level in or out, with everything inside them. Plain Tab adds
 * four spaces however deep the item is, and one that's too deep stops being a bullet.
 */
function moveItems(by: 1 | -1): StateCommand {
  const otherwise = by > 0 ? indentMore : indentLess;
  return ({ state, dispatch }) => {
    const { doc, selection } = state;
    const first = doc.lineAt(selection.main.from);
    const item = selection.ranges.length === 1 ? itemOnLine(state, first) : null;
    if (!item) return otherwise({ state, dispatch });

    const column = columnOf(first);
    let target = 0;
    if (by > 0) {
      const list = item.parent!;
      const above = item.prevSibling?.name === "ListItem" ? item.prevSibling : list.prevSibling?.getChildren("ListItem").pop();
      // The first item has nothing to go under.
      if (!above) return true;
      const inside = [...above.getChildren("BulletList"), ...above.getChildren("OrderedList")].pop();
      const mark = above.getChild("ListMark")!;
      const aboveLine = doc.lineAt(above.from);
      target = inside
        ? columnOf(doc.lineAt(inside.from))
        : columnOf(aboveLine) + Math.max(4, mark.to - mark.from + 1);
    } else {
      const outer = item.parent?.parent;
      if (outer?.name === "ListItem") target = columnOf(doc.lineAt(outer.from));
    }
    const shift = target - column;
    if (!shift || shift > 0 !== by > 0) return true;

    let end = item.to;
    for (let pos = first.from; pos <= selection.main.to; pos = doc.lineAt(pos).to + 1) {
      end = Math.max(end, pos, itemOnLine(state, doc.lineAt(pos))?.to ?? 0);
    }
    const moves: ChangeSpec[] = [];
    for (let pos = first.from; pos <= end; pos = doc.lineAt(pos).to + 1) {
      const line = doc.lineAt(pos);
      const indent = /^\s*/.exec(line.text)![0];
      if (indent.length === line.length) continue;
      const insert = " ".repeat(Math.max(0, columnOf(line) + shift));
      moves.push({ from: line.from, to: line.from + indent.length, insert });
    }
    let changes = state.changes(moves);
    const after = state.update({ changes }).state;
    const moved = itemOnLine(after, after.doc.lineAt(first.from));
    if (moved) changes = changes.compose(after.changes(renumber(after, moved)));
    dispatch(
      state.update({
        changes,
        // Stays with the text, not in front of the new spaces.
        selection: selection.map(changes, 1),
        scrollIntoView: true,
        userEvent: by > 0 ? "input.indent" : "delete.dedent",
      }),
    );
    return true;
  };
}

/** A new line that belongs to the same list item, lined up with the item's text. */
const newlineInItem: StateCommand = ({ state, dispatch }) => {
  const { main } = state.selection;
  const line = state.doc.lineAt(main.from);
  const item = itemOnLine(state, line);
  const mark = item?.getChild("ListMark");
  const textStart = item?.getChild("Task")?.getChild("TaskMarker")?.to ?? mark?.to;
  if (!mark || !textStart || main.from <= textStart) return insertNewlineKeepIndent({ state, dispatch });
  const insert = `\n${" ".repeat(columnOf(line) + textStart + 1 - mark.from)}`;
  dispatch(state.update(state.replaceSelection(insert), { scrollIntoView: true, userEvent: "input" }));
  return true;
};

const newline: StateCommand = (target) => {
  const { state } = target;
  const { main } = state.selection;
  const line = state.doc.lineAt(main.from);
  // On a second line of an item, Enter keeps that line's indent. An empty one ends the item.
  const inItem = /^\s+\S/.test(line.text) && !itemOnLine(state, line) && itemAt(state, main.from);
  if (inItem && !line.text.trimStart().startsWith(">")) return insertNewlineKeepIndent(target);
  if (/^\s+$/.test(line.text) && main.empty && line.from && itemAt(state, line.from - 1)) {
    target.dispatch(state.update({ changes: { from: line.from, to: line.to }, userEvent: "delete" }));
    return true;
  }
  return continueList(target) || insertNewlineKeepIndent(target);
};

/** Pasting an address over selected text turns that text into a link. */
function pasteLink(event: ClipboardEvent, view: EditorView) {
  const { state } = view;
  const { ranges, main } = state.selection;
  let url = event.clipboardData?.getData("text/plain").trim() ?? "";
  if (ranges.length > 1 || !/^(https?:\/\/|www\.|mailto:)\S+$/i.test(url)) return false;

  const selected = state.sliceDoc(main.from, main.to);
  const text = selected.trim();
  if (!text || text.includes("\n")) return false;
  const from = main.from + selected.indexOf(text);
  const to = from + text.length;

  let fits = true;
  syntaxTree(state).iterate({
    from,
    to,
    enter(node) {
      if (node.from >= to || node.to <= from) return;
      const cutsThrough = (node.from < from && node.to < to) || (node.from > from && node.to > to);
      if (cutsThrough || /Link|URL|Image|Code|Json/.test(node.name)) fits = false;
    },
  });
  if (!fits) return false;

  if (/^www\./i.test(url)) url = `https://${url}`;
  // Brackets would end the link early.
  url = url.replace(/[()<>\\]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);
  const insert = `[${text}](${url})`;
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + insert.length },
    scrollIntoView: true,
    userEvent: "input.paste",
  });
  return true;
}

/** The address under a plain click. With Shift, Option or Ctrl held, a click works as in any text. */
function clickedLink(event: MouseEvent) {
  if (event.button !== 0 || event.shiftKey || event.altKey || event.ctrlKey) return null;
  return (event.target as HTMLElement).closest<HTMLElement>("[data-url]")?.dataset.url ?? null;
}

const extensions: Extension = [
  // Keeps any line ending already in a note. Pasted ones become "\n", as in any text field.
  EditorState.lineSeparator.of("\n"),
  EditorView.clipboardInputFilter.of((text) => text.replace(/\r\n?/g, "\n")),
  history(),
  // Cmd+Enter is deliberately not bound here: App.vue completes the item with it.
  keymap.of([
    { key: "Backspace", run: deleteMarkupBackward },
    { key: "Mod-z", run: undo, shift: redo, preventDefault: true },
    { key: "Tab", run: moveItems(1), shift: moveItems(-1) },
    ...standardKeymap,
  ]),
  indentUnit.of("    "),
  notesMarkdown,
  syntaxHighlighting(highlighting),
  decorations,
  cursor,
  placeholder("Notes"),
  EditorView.lineWrapping,
  EditorView.contentAttributes.of({ "aria-label": "Notes" }),
  Prec.highest(EditorView.domEventHandlers({ copy: ignoreEmptyCopy, cut: ignoreEmptyCopy, paste: pasteLink })),
];

export interface EditorOptions {
  onChange: (text: string) => void;
  onOpenLink: (url: string) => void;
  /** For quick capture, where Enter saves: Shift+Enter does what Enter does elsewhere. */
  enterSaves?: boolean;
  /** Pixels at the bottom that something floats over, so the cursor stays above it. */
  coveredBelow?: number;
}

export function createEditor(parent: HTMLElement, text: string, options: EditorOptions) {
  ruler ??= document.createElement("canvas").getContext("2d")!;
  ruler.font = getComputedStyle(parent).font;
  return new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      extensions: [
        // Comes before the standard keys, which also use Enter. Capture.vue does the saving.
        keymap.of([
          options.enterSaves
            ? { key: "Enter", run: () => true, shift: newline }
            : { key: "Enter", run: newline, shift: newlineInItem },
        ]),
        extensions,
        EditorView.scrollMargins.of(() => ({ bottom: options.coveredBelow ?? 0 })),
        EditorView.domEventHandlers({
          // Keeps the cursor out of the link, which would show its symbols.
          mousedown: (e) => clickedLink(e) !== null,
          click(e) {
            const url = clickedLink(e);
            // The second click of a double click shouldn't open it again.
            if (url && e.detail < 2) options.onOpenLink(url);
            return url !== null;
          },
        }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) options.onChange(update.state.sliceDoc());
        }),
      ],
    }),
  });
}
