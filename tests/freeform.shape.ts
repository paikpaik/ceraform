import type { Freeform, Vec3 } from "../src/bridge/model";
import { createShape } from "../src/features/objects/presets";

/** 고리마다 반지름이 같은 자유형. */
export const freeform = (radii: number[], levels: number[]): Freeform => ({
  type: "freeform",
  rings: levels.map((y, i) =>
    Array.from({ length: 8 }, (_, j): Vec3 => {
      const angle = (2 * Math.PI * j) / 8;
      return [radii[i] * Math.cos(angle), y, -radii[i] * Math.sin(angle)];
    }),
  ),
  wallMm: 6,
  rimMm: null,
  floorMm: 7,
  cornerMm: 8,
});

/** 새로 만들 때의 모양. */
export const baseSize = () => createShape("freeform", [], null).generator as Freeform;
