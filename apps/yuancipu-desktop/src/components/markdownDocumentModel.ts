export type MarkdownBlockKind =
  | "paragraph"
  | "heading-1"
  | "heading-2"
  | "heading-3"
  | "heading-4"
  | "heading-5"
  | "heading-6"
  | "unordered"
  | "ordered"
  | "quote"
  | "divider"
  | "fence";

export type MarkdownBlock = {
  id: string;
  kind: MarkdownBlockKind;
  prefix: string;
  text: string;
  ending: string;
};

let blockSequence = 0;

export function parseMarkdownDocument(source: string): MarkdownBlock[] {
  if (!source) return [createMarkdownBlock("paragraph", "", "", "")];
  const blocks: MarkdownBlock[] = [];
  let cursor = 0;
  while (cursor < source.length) {
    let lineEnd = cursor;
    while (lineEnd < source.length && source[lineEnd] !== "\r" && source[lineEnd] !== "\n") {
      lineEnd += 1;
    }
    let ending = "";
    if (source[lineEnd] === "\r" && source[lineEnd + 1] === "\n") ending = "\r\n";
    else if (source[lineEnd] === "\r") ending = "\r";
    else if (source[lineEnd] === "\n") ending = "\n";
    blocks.push(classifyMarkdownLine(source.slice(cursor, lineEnd), ending));
    cursor = lineEnd + ending.length;
  }
  return blocks.length ? blocks : [createMarkdownBlock("paragraph", "", "", "")];
}

export function serializeMarkdownDocument(blocks: MarkdownBlock[]) {
  return blocks.map((block) => block.prefix + block.text + block.ending).join("");
}

export function dominantLineEnding(blocks: MarkdownBlock[]) {
  const counts = new Map<string, number>([["\n", 0], ["\r\n", 0], ["\r", 0]]);
  blocks.forEach((block) => {
    if (block.ending) counts.set(block.ending, (counts.get(block.ending) ?? 0) + 1);
  });
  return [...counts.entries()].sort((left, right) => right[1] - left[1])[0]?.[0] || "\n";
}

export function changeMarkdownBlockKind(block: MarkdownBlock, kind: MarkdownBlockKind): MarkdownBlock {
  return {
    ...block,
    kind,
    prefix: markerForKind(kind, block),
    text: block.kind === "divider" && !block.text ? "" : block.text,
  };
}

export function createMarkdownBlock(
  kind: MarkdownBlockKind,
  text: string,
  ending: string,
  prefix = markerForKind(kind),
) {
  blockSequence += 1;
  return {
    id: "md-block-" + Date.now().toString(36) + "-" + blockSequence.toString(36),
    kind,
    prefix,
    text,
    ending,
  };
}

export function markerForKind(kind: MarkdownBlockKind, existing?: MarkdownBlock) {
  switch (kind) {
    case "heading-1": return "# ";
    case "heading-2": return "## ";
    case "heading-3": return "### ";
    case "heading-4": return "#### ";
    case "heading-5": return "##### ";
    case "heading-6": return "###### ";
    case "unordered": return (existing?.prefix.match(/^\s*/)?.[0] ?? "") + "- ";
    case "ordered": return (existing?.prefix.match(/^\s*/)?.[0] ?? "") + "1. ";
    case "quote": return (existing?.prefix.match(/^\s*/)?.[0] ?? "") + "> ";
    case "divider": return "---";
    case "fence": return existing?.prefix || String.fromCharCode(96).repeat(3);
    default: return "";
  }
}

function classifyMarkdownLine(line: string, ending: string): MarkdownBlock {
  const heading = line.match(/^(#{1,6})([ \t]+)(.*)$/);
  if (heading) {
    return createMarkdownBlock(
      ("heading-" + heading[1].length) as MarkdownBlockKind,
      heading[3],
      ending,
      heading[1] + heading[2],
    );
  }
  const unordered = line.match(/^(\s*[-+*][ \t]+)(.*)$/);
  if (unordered) return createMarkdownBlock("unordered", unordered[2], ending, unordered[1]);
  const ordered = line.match(/^(\s*\d+[.)][ \t]+)(.*)$/);
  if (ordered) return createMarkdownBlock("ordered", ordered[2], ending, ordered[1]);
  const quote = line.match(/^(\s*>[ \t]?)(.*)$/);
  if (quote) return createMarkdownBlock("quote", quote[2], ending, quote[1]);
  if (/^\s*\x60{3,}/.test(line)) return createMarkdownBlock("fence", "", ending, line);
  if (/^\s*(?:-{3,}|\*{3,}|_{3,}|━{3,})\s*$/.test(line)) {
    return createMarkdownBlock("divider", "", ending, line);
  }
  return createMarkdownBlock("paragraph", line, ending, "");
}
