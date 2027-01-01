/** A piece of a line in the release notes. */
export interface NotePart {
  text: string;
  bold?: boolean;
  code?: boolean;
  link?: string;
}
export interface NoteBlock {
  tag: "h3" | "h4" | "p";
  bullet: boolean;
  parts: NotePart[];
}

/** The markdown that docs/releases uses: headings, lists, bold, code and links. */
export function noteBlocks(notes: string): NoteBlock[] {
  // How to install it by hand is only for the download page.
  const [news] = notes.split(/^## Install/m);
  return news
    .split("\n")
    .filter((line) => line.trim())
    .map((line) => {
      const [, mark, text] = line.match(/^(#{1,6}|[-*])\s+(.*)$/) ?? [, "", line];
      const heading = mark!.startsWith("#");
      const tag = !heading ? "p" : mark!.length < 3 ? "h3" : "h4";
      return { tag, bullet: !!mark && !heading, parts: parts(text!) };
    });
}

function parts(text: string): NotePart[] {
  return text
    .split(/(\*\*.+?\*\*|`[^`]+`|\[[^\]]+\]\([^)]+\))/)
    .filter(Boolean)
    .map((part) => {
      if (/^\*\*.+\*\*$/.test(part)) return { text: part.slice(2, -2), bold: true };
      if (/^`.+`$/.test(part)) return { text: part.slice(1, -1), code: true };
      const link = part.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
      return link ? { text: link[1], link: link[2] } : { text: part };
    });
}
