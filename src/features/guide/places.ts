import type { Generator, SceneObject } from "../../bridge/model";
import { takesFeet } from "../feet/feet";
import { canMold } from "../mold/mold";
import { isVessel, isWheel, takesLid, type ShapeKind, type WheelKind } from "../objects/presets";
import { spotsOf } from "../texture/texture";
import { takesTouch } from "../touch/touch";

export type Place =
  | "파트" | "모양" | "제작 치수" | "더하기" | "석고 몰드" | "손맛" | "표면 문양" | "유약" | "도안"
  | "배치" | "점토" | "소성";

/** 가이드에서 바로 가는 곳. */
export type Go =
  /** 새 형태를 더한다. */
  | { to: "add"; kind: Exclude<ShapeKind, "sweep" | "spout"> | WheelKind }
  /** 고른 기물에 맞춰 더한다. */
  | { to: "attach"; kind: "sweep" | "spout" }
  /** 오른쪽 패널의 묶음을 연다. `fits`가 있으면 그런 기물에서만 쓸 수 있다. */
  | { to: "section"; title: Place; fits?(generator: Generator): boolean }
  | { to: "photo" }
  | { to: "chat" };

const FITS: Partial<Record<Place, (object: SceneObject) => boolean>> = {
  파트: ({ generator }) => generator.type === "boolean",
  모양: ({ generator }) => generator.type !== "boolean" && generator.type !== "sculpted",
  "석고 몰드": ({ generator, mold }) => mold !== null || canMold(generator),
  손맛: ({ generator, touch }) => touch !== null || takesTouch(generator),
  "표면 문양": ({ generator, textures }) => textures.length > 0 || spotsOf(generator).length > 0,
  도안: ({ generator }) => isWheel(generator) || (generator.type !== "boolean" && generator.type !== "sculpted"),
};

/** 기물을 고르지 않아도 있는 묶음. */
const SHARED: Place[] = ["점토", "소성"];

/**
 * 이 일을 할 기물. 고른 것이 맞으면 그대로 두고, 아니면 처음 맞는 것.
 * 기물이 필요 없으면 null, 필요한데 맞는 것이 없으면 undefined.
 */
export function targetFor(go: Go, objects: SceneObject[], selected: SceneObject | null): SceneObject | null | undefined {
  if (go.to !== "section" && go.to !== "attach") return null;
  if (go.to === "section" && SHARED.includes(go.title)) return null;
  const fits = (object: SceneObject) =>
    go.to === "attach"
      ? isVessel(object.generator)
      : (FITS[go.title]?.(object) ?? true) && (go.fits?.(object.generator) ?? true);
  return selected && fits(selected) ? selected : objects.find(fits);
}

export const TAKES_LID = { to: "section", title: "더하기", fits: takesLid } satisfies Go;
export const TAKES_FEET = { to: "section", title: "더하기", fits: takesFeet } satisfies Go;
