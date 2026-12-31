import type { Generator, Touch } from "../../bridge/model";
import { bodyOf, foundation, isVessel, spanX } from "../objects/presets";

/** 손맛을 줄 수 있는 형상인지. 벽을 세운 기물만 된다. */
export const takesTouch = isVessel;
export const hasCoils = (generator: Generator) => foundation(generator).type === "coil";
export const isStill = ({ swayMm, rimMm, coil }: Touch) => swayMm === 0 && rimMm === 0 && coil === 0;

const half = (value: number) => Math.round(value * 2) / 2;
const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** 기물 크기에 어울리게 시작하는 손맛. 손으로 만들었구나 싶을 만큼만 흔든다. */
export function startTouch(generator: Generator): Touch {
  const shape = foundation(generator);
  const [from, to] = spanX(shape);
  const height = bodyOf(generator)?.height ?? 80;
  return {
    swayMm: half(clamp((to - from) * 0.018, 0.5, 5)),
    rimMm: half(clamp(height * 0.025, 0.5, 4)),
    coil: shape.type === "coil" ? 0.4 : 0,
    seed: 1,
  };
}

/** 같은 세기로 다른 모양. */
export const shaken = <T extends { seed: number }>(value: T): T => ({ ...value, seed: (value.seed % 9999) + 1 });

export function touchText(touch: Touch | null, coiled: boolean): string {
  if (!touch || isStill(touch)) return "없음";
  return [
    touch.swayMm > 0 && `휨 ${touch.swayMm} mm`,
    touch.rimMm > 0 && `입구 ${touch.rimMm} mm`,
    coiled && touch.coil > 0 && `코일 ${Math.round(touch.coil * 100)}%`,
  ]
    .filter(Boolean)
    .join(" · ");
}
