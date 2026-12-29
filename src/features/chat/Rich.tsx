import { Fragment, type ReactNode } from "react";

/** 굵은 글씨와 코드만 안다. 나머지는 글자 그대로 보인다. */
const inline = (text: string): ReactNode[] =>
  text.split(/(\*\*[^*\n]+\*\*|`[^`\n]+`)/).map((piece, i) =>
    piece.length > 4 && piece.startsWith("**") && piece.endsWith("**") ? (
      <strong key={i}>{piece.slice(2, -2)}</strong>
    ) : piece.length > 2 && piece.startsWith("`") && piece.endsWith("`") ? (
      <code key={i}>{piece.slice(1, -1)}</code>
    ) : (
      <Fragment key={i}>{piece}</Fragment>
    ),
  );

const BULLET = /^\s*(?:[-*•]|\d+[.)])\s+/;

/** Claude가 쓴 글. 문단과 목록으로 나눠 보인다. */
export function Rich({ text }: { text: string }) {
  const blocks: { list: "ul" | "ol" | null; lines: string[] }[] = [];
  let open = false;
  for (const line of text.split("\n")) {
    if (!line.trim()) {
      open = false;
      continue;
    }
    const list = BULLET.test(line) ? (/^\s*\d/.test(line) ? "ol" : "ul") : null;
    const last = blocks.at(-1);
    // 목록은 빈 줄로 떨어져 있어도 하나로 잇는다.
    if (last && last.list === list && (open || list)) last.lines.push(line);
    else blocks.push({ list, lines: [line] });
    open = true;
  }
  return blocks.map(({ list: List, lines }, i) =>
    List ? (
      <List key={i}>
        {lines.map((line, j) => (
          <li key={j}>{inline(line.replace(BULLET, ""))}</li>
        ))}
      </List>
    ) : (
      <p key={i}>{inline(lines.map((line) => line.replace(/^#+\s+/, "")).join("\n"))}</p>
    ),
  );
}
