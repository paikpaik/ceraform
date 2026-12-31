import type { Restored } from "../../bridge/commands";
import type { Clay, Firing } from "../../bridge/model";
import { sameFiring } from "../glaze/firing";

export interface Choice<T> {
  title: string;
  item: T;
}

/** 프리셋에서 골랐으면 같은 프리셋인지로, 아니면 값으로 견준다. */
export const sameClay = (a: Clay, b: Clay) =>
  a.presetId !== null || b.presetId !== null
    ? a.presetId === b.presetId
    : a.name === b.name &&
      a.dryingRate === b.dryingRate &&
      a.firingRate === b.firingRate &&
      a.densityGPerCm3 === b.densityGPerCm3 &&
      a.firedColor === b.firedColor &&
      a.expansion === b.expansion &&
      a.source === b.source;

export const sameKiln = (a: Firing, b: Firing) => a.name === b.name && sameFiring(a, b);

/** 고를 수 있는 것과, 그 가운데 지금 정해 둔 것의 자리. 목록에 없는 지금 작품의 값과 정해 둔 값도 고를 수 있다. */
export function choicesFor<T>(
  chosen: T | null,
  groups: { title: string; items: T[] }[],
  /** null이면 목록에 더하지 않는다. */
  current: T | null,
  same: (a: T, b: T) => boolean,
): { list: Choice<T>[]; at: number } {
  const list = groups.flatMap(({ title, items }) => items.map((item) => ({ title, item })));
  const has = (one: T) => list.some(({ item }) => same(item, one));
  if (current && !has(current)) list.push({ title: "지금 작품", item: current });
  if (chosen && !has(chosen)) list.push({ title: "정해 둔 값", item: chosen });
  return { list, at: chosen ? list.findIndex(({ item }) => same(item, chosen)) : -1 };
}

export function restoredText({ added, renamed, same }: Restored): string {
  if (!added) return same ? "백업에 든 것이 이미 모두 있습니다" : "백업에 저장한 항목이 없습니다";
  return [
    `${added}개를 더했습니다`,
    renamed.length > 0 && `이름이 겹쳐 바꾼 것: ${renamed.join(", ")}`,
    same > 0 && `이미 있던 ${same}개는 그대로 두었습니다`,
  ]
    .filter(Boolean)
    .join(". ");
}
