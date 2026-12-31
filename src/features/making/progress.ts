const KEY = "ceraform.making";
/** 오래된 것부터 잊는다. */
const KEEP = 50;

type Saved = Record<string, string[]>;

function read(): Saved {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") as unknown;
    return saved && typeof saved === "object" ? (saved as Saved) : {};
  } catch {
    return {};
  }
}

/** 이 컴퓨터에서 끝낸 단계들. 파일을 건네받은 사람은 처음부터 시작한다. */
export const doneOf = (piece: string): string[] => read()[piece] ?? [];

export function rememberDone(piece: string, done: string[]) {
  const { [piece]: _, ...others } = read();
  const kept = Object.entries(others).slice(-(KEEP - 1));
  localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(done.length ? [...kept, [piece, done]] : kept)));
}
