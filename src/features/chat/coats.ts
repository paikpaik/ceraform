import type { Coat, Glaze, SceneObject } from "../../bridge/model";
import { firstCoat, GLAZES } from "../glaze/glazes";
import { isRecord, type Args } from "./shapes";

/** 이름을 주면 그 유약에서 시작해 함께 준 값만 바꾼다. */
function glazeFrom(wanted: unknown, mine: Glaze[]): Glaze {
  const { name, ...rest }: Args = typeof wanted === "string" ? { name: wanted } : isRecord(wanted) ? wanted : {};
  if (typeof name !== "string") throw new Error("glaze에 유약 이름을 주거나 {name, color, …}로 정해 주세요");
  const known = [...mine, ...GLAZES].find((glaze) => glaze.name === name);
  if (!known && typeof rest.color !== "string") {
    throw new Error(`'${name}' 유약이 없습니다. 있는 유약: ${[...GLAZES, ...mine].map((g) => g.name).join(", ")}. 새로 만들려면 color를 함께 주세요`);
  }
  const base: Glaze = known ?? { ...GLAZES[0], name, opacity: 0.6, breaking: 0.3 };
  return merge(base, rest);
}

function merge<T extends object>(base: T, patch: Args): T {
  const unknown = Object.keys(patch).find((key) => !(key in base));
  if (unknown) throw new Error(`${unknown}은(는) 모르는 값입니다. 쓸 수 있는 값: ${Object.keys(base).join(", ")}`);
  return { ...base, ...patch };
}

export function coatsFrom(list: unknown[], object: SceneObject, mine: Glaze[]): Coat[] {
  return list.map((item, i) => {
    const { glaze, ...rest } = isRecord(item) ? item : { glaze: item };
    const base = firstCoat(glazeFrom(glaze, mine), object);
    // 덧입힌 유약의 아래 끝은 담근 선이라 안팎이 같다.
    return merge(i > 0 && rest.area !== "inside" ? { ...base, levelInside: true } : base, rest);
  });
}
