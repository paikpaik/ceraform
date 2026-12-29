import tools from "../../../src-tauri/src/chat/tools.json";

export type Item =
  /** `touched`는 지난 답 뒤로 사용자가 화면에서 직접 바꾼 것. */
  | { type: "you"; text: string; photos: string[]; touched: string[] }
  | { type: "claude"; text: string }
  | { type: "edit"; text: string }
  | { type: "note"; text: string }
  | { type: "alert"; text: string }
  /** 이 답이 바꾼 것을 한 번에 되돌릴 수 있는 자리. */
  | { type: "undo"; steps: number; revision: number };

export interface Talk {
  id: string;
  /** Claude Code의 세션. 첫 답을 받기 전에는 없다. */
  session: string | null;
  at: number;
  items: Item[];
}

/** 한 프로젝트에서 나눈 대화. */
export interface Book {
  project: string;
  /** 최근에 말한 것부터. */
  talks: Talk[];
}

const KEEP = 30;

/** 저장된 내용을 읽는다. 알아볼 수 없으면 새로 시작한다. */
export function bookFrom(project: string, saved: unknown): Book {
  const talks = (saved as Partial<Book> | null)?.talks;
  return { project, talks: Array.isArray(talks) ? talks : [] };
}

export const newTalk = (): Talk => ({ id: crypto.randomUUID(), session: null, at: Date.now(), items: [] });

export const titleOf = (talk: Talk) => {
  const first = talk.items.find((item) => item.type === "you");
  return first?.text || "사진으로 시작한 대화";
};

/** 대화 하나를 고쳐 맨 앞에 놓는다. */
export function put(book: Book, id: string, change: (talk: Talk) => Talk): Book {
  const talk = book.talks.find((one) => one.id === id);
  if (!talk) return book;
  return { ...book, talks: [change(talk), ...book.talks.filter((one) => one !== talk)].slice(0, KEEP) };
}

/** Claude Code가 한 줄씩 내보내는 것 가운데 쓰는 부분. */
export interface Line {
  type: string;
  session_id?: string;
  event?: {
    type: string;
    content_block?: { type: string; name?: string };
    delta?: { type: string; text?: string };
  };
  is_error?: boolean;
  result?: string;
  /** 우리가 붙인 마지막 줄. */
  ok?: boolean;
  complaint?: string;
}

const TITLES = new Map(tools.map((tool) => [`mcp__ceraform__${tool.name}`, tool.title]));
export const THINKING = "생각하는 중";

/** 이 줄로 하는 일이 바뀌면 그 이름. 글을 쓰기 시작하면 빈 글. */
export function doingFrom({ event }: Line): string | null {
  if (event?.type !== "content_block_start") return null;
  const block = event.content_block;
  if (block?.type === "text") return "";
  if (block?.type === "tool_use") return TITLES.get(block.name ?? "") ?? THINKING;
  return THINKING;
}

/** 글이 오면 붙인다. 새 문단이 시작되면 따로 쌓는다. */
export function write(items: Item[], { event }: Line): Item[] {
  if (event?.type === "content_block_start" && event.content_block?.type === "text") return [...items, { type: "claude", text: "" }];
  if (event?.type !== "content_block_delta" || event.delta?.type !== "text_delta") return items;
  const at = items.findLastIndex((item) => item.type === "claude");
  return items.map((item, i) => (i === at && item.type === "claude" ? { ...item, text: item.text + (event.delta!.text ?? "") } : item));
}

/** 보내는 말. 지금 상황을 앞에 붙인다. */
export const messageWith = (context: unknown, text: string, before: Item[] = []) => {
  const past = before.flatMap((item) =>
    item.type === "you" ? [`사용자: ${item.text}`] : item.type === "claude" && item.text ? [`당신: ${item.text}`] : [],
  );
  return [
    past.length && `<지난 대화>\n${past.join("\n").slice(-12000)}\n</지난 대화>`,
    `<화면>\n${JSON.stringify(context)}\n</화면>`,
    text || "사진을 봐 주세요.",
  ]
    .filter(Boolean)
    .join("\n\n");
};
