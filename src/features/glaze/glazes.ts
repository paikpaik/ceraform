import type { Coat, Glaze, SceneObject } from "../../bridge/model";

const glaze = (name: string, color: string, look: Partial<Omit<Glaze, "name" | "color">>): Glaze => ({
  name,
  color,
  gloss: 0.9,
  opacity: 0.5,
  breaking: 0.3,
  speckle: 0,
  crackle: 0,
  ...look,
});

/** 흔히 쓰는 유약의 짐작한 모습. 실제 색은 흙, 두께, 가마에 따라 다르다. */
export const GLAZES: Glaze[] = [
  glaze("투명유", "#f4f3ec", { opacity: 0.04, breaking: 0 }),
  glaze("백유", "#f1eee6", { gloss: 0.75, opacity: 0.88, breaking: 0.45 }),
  glaze("무광 백유", "#ebe7dd", { gloss: 0.08, opacity: 0.95, breaking: 0.35 }),
  glaze("청자유", "#a4c4b1", { opacity: 0.6, crackle: 0.6, breaking: 0.4 }),
  glaze("청백유", "#cfe2e4", { opacity: 0.55, breaking: 0.4 }),
  glaze("재유", "#a9a27a", { gloss: 0.65, opacity: 0.4, breaking: 0.6, speckle: 0.12 }),
  glaze("이라보", "#b8935a", { gloss: 0.5, opacity: 0.65, breaking: 0.7, speckle: 0.35 }),
  glaze("철유", "#7a3f1d", { gloss: 0.8, opacity: 0.85, breaking: 0.6 }),
  glaze("흑유", "#17120f", { gloss: 0.95, opacity: 0.97, breaking: 0.7 }),
  glaze("청유", "#1f4a92", { opacity: 0.75, breaking: 0.5 }),
  glaze("진사", "#8e1f22", { opacity: 0.8, breaking: 0.7 }),
  glaze("백화장토", "#ece6d8", { gloss: 0, opacity: 0.92, breaking: 0.25 }),
];

/** 처음 입힐 때는 굽 끝을 3mm 남긴다. 뚜껑은 턱까지 남겨 기물과 붙지 않게 한다. */
export function firstCoat(glaze: Glaze, object: SceneObject): Coat {
  const { generator } = object;
  const fromMm = generator.type === "lid" ? generator.flangeMm + 0.5 : 3;
  return { glaze, area: "all", fromMm, toMm: null, dripMm: 0, underside: false, levelInside: false };
}

/** 덧입힐 때는 입술 쪽 3분의 1에서 시작한다. */
export const overCoat = (glaze: Glaze, heightMm: number): Coat => ({
  glaze,
  area: "all",
  fromMm: Math.round(heightMm * 0.67),
  toMm: null,
  dripMm: Math.round(heightMm * 0.08),
  underside: false,
  levelInside: true,
});

/** 바탕 위에 입혔을 때 보이는 색. 셰이더의 평평한 곳과 같은 식이다. */
export function seenColor(over: string, { color, opacity }: Glaze): string {
  const linear = (hex: string) => [1, 3, 5].map((i) => (parseInt(hex.slice(i, i + 2), 16) / 255) ** 2.2);
  const [base, glaze] = [linear(over), linear(color)];
  const seen = base.map((b, k) => (b * glaze[k] * (1 - opacity) + glaze[k] * opacity) ** (1 / 2.2) * 255);
  return `rgb(${seen.map(Math.round).join(" ")})`;
}
