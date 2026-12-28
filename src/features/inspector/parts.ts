import type { Generator, Part } from "../../bridge/model";

type Joined = Extract<Generator, { type: "boolean" }>;

/** 합친 객체 안의 파트까지 가는 번호들. 합친 파트 안에 다시 합친 파트가 있을 수 있다. */
export type PartPath = number[];

export function partAt(generator: Generator, path: PartPath): Part | null {
  const [index, ...rest] = path;
  const part = generator.type === "boolean" ? generator.parts[index] : undefined;
  if (!part) return null;
  return rest.length ? partAt(part.generator, rest) : part;
}

/** 파트 하나를 바꾼 새 형상. `next`가 null이면 뺀다. */
export function withPart(generator: Generator, path: PartPath, next: Part | null): Generator {
  if (generator.type !== "boolean" || !path.length) return generator;
  const [index, ...rest] = path;
  const old = generator.parts[index];
  const replaced = rest.length ? { ...old, generator: withPart(old.generator, rest, next) } : next;
  const parts = generator.parts.flatMap((part, i) => (i !== index ? part : (replaced ?? [])));
  // 기준 파트만 남으면 합치기 전으로 돌아간다. 기준 파트의 배치는 합친 객체와 같다.
  return parts.length > 1 ? { ...generator, parts } : parts[0].generator;
}

/** 파트 목록을 보여 줄 합친 형상과 그 자리. 고른 파트가 합친 형상이면 그 안을 연다. */
export function openGroup(generator: Generator, path: PartPath): { path: PartPath; group: Joined } | null {
  for (let depth = path.length; depth >= 0; depth--) {
    const at = path.slice(0, depth);
    const inside = depth ? partAt(generator, at)?.generator : generator;
    if (inside?.type === "boolean") return { path: at, group: inside };
  }
  return null;
}
