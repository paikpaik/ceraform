import type { Clay, Coat, Firing, Glaze, Layer, MixedGlaze, PlainGlaze, Recipe, SceneObject } from "../../bridge/model";
import { fire, isMixed, linear, hexOf, rawThickness, seenThrough, type Rgb } from "./fired";
import { findMaterial } from "./materials";

type Parts = Record<string, number>;

export const recipeOf = (base: Parts, additions: Parts = {}): Recipe => {
  const rows = (parts: Parts) => Object.entries(parts).map(([name, amount]) => ({ material: findMaterial(name)!, amount }));
  return { base: rows(base), additions: rows(additions) };
};
const mixed = (name: string, base: Parts, additions?: Parts): MixedGlaze => ({ name, recipe: recipeOf(base, additions), samples: [] });
const plain = (name: string, color: string, look: Partial<PlainGlaze>): PlainGlaze => ({
  name,
  color,
  gloss: 0.9,
  opacity: 0.6,
  breaking: 0.3,
  speckle: 0,
  crackle: 0,
  ...look,
});

/** 백자 기본유. 여기에 발색제를 더한 것이 많다. */
const CLEAR = { 부여장석: 32, 카올린: 23, 규석: 22, 석회석: 24 };
const CELADON = { 칼리장석: 45, 석회석: 19, 하동카올린: 10, 규석: 26 };

/** 1250℃ 안팎에서 시작하기 좋은 예시 배합. */
export const GLAZES: Glaze[] = [
  mixed("투명유", CLEAR),
  mixed("백유", CLEAR, { 규산지르코늄: 12 }),
  mixed("무광 백유", { 부여장석: 39, 카올린: 33, 석회석: 23, 백운석: 5 }, { 규산지르코늄: 5 }),
  mixed("청자유", CELADON, { 산화철: 1.5 }),
  mixed("청백유", CELADON, { 산화철: 0.3 }),
  mixed("재유", { 부여장석: 30, 참나무재: 15, 물토: 15, 규석: 20, 석회석: 10, 카올린: 10 }),
  mixed("황유", CLEAR, { 산화철: 4 }),
  mixed("철유", CLEAR, { 산화철: 7 }),
  mixed("흑유", { 부여장석: 43, 규석: 19, 카올린: 15, 석회석: 13 }, { 산화철: 10 }),
  mixed("청유", CLEAR, { 산화코발트: 0.8 }),
  mixed("동유", CLEAR, { 탄산동: 3 }),
  mixed("진사", { 볏짚재: 35, 부여장석: 26, 참나무재: 26, 탄산바륨: 9 }, { 탄산동: 1.7, 산화주석: 1 }),
  plain("백화장토", "#ece6d8", { gloss: 0, opacity: 0.92, breaking: 0.25 }),
  plain("색 지정", "#9fb8c4", {}),
];

export const DEFAULT_LAYER: Layer = { type: "dip", specificGravity: 1.45, seconds: 3, times: 1 };

/** 처음 입힐 때는 굽 끝을 3mm 남긴다. 뚜껑은 턱까지 남겨 기물과 붙지 않게 한다. */
export function firstCoat(glaze: Glaze, object: SceneObject): Coat {
  const { generator } = object;
  const fromMm = generator.type === "lid" ? generator.flangeMm + 0.5 : 3;
  return { glaze, area: "all", fromMm, toMm: null, dripMm: 0, underside: false, levelInside: false, layer: DEFAULT_LAYER };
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
  layer: DEFAULT_LAYER,
});

/** 유약을 보는 데 필요한 가마와 흙. */
export interface Kiln {
  firing: Firing;
  clay: Clay;
}

/** 평평한 곳에서 보이는 색과 광택. 셰이더와 같은 식이다. */
export function lookOf(glaze: Glaze, { firing, clay }: Kiln, layer: Layer = DEFAULT_LAYER): { color: string; gloss: number } {
  if (isMixed(glaze)) {
    const fired = fire(glaze, firing, clay);
    return { color: seenThrough(fired, clay.firedColor, rawThickness(layer)), gloss: fired.gloss };
  }
  const [base, over] = [linear(clay.firedColor), linear(glaze.color)];
  const seen = base.map((b, i) => b * over[i] * (1 - glaze.opacity) + over[i] * glaze.opacity) as Rgb;
  return { color: hexOf(seen), gloss: glaze.gloss };
}
