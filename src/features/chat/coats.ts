import type { Coat, Firing, Glaze, Ingredient, Layer, Material, MixedGlaze, PlainGlaze, Recipe, SceneObject } from "../../bridge/model";
import { fire, flowOf, isMixed, meltName, rawThickness, reachesFloor } from "../glaze/fired";
import { ATMOSPHERES, coneOf, COOLINGS } from "../glaze/firing";
import { FLUXES, OXIDES, totalOf } from "../glaze/chemistry";
import { DEFAULT_LAYER, firstCoat, GLAZES, lookOf, type Kiln } from "../glaze/glazes";
import { carried } from "../glaze/similar";
import { outlook } from "../glaze/swing";
import { habitText } from "../glaze/ConeRecords";
import { findMaterial, MATERIALS } from "../glaze/materials";
import { isRecord, numberArg, textArg, tidy, type Args } from "./shapes";

/** 사용자가 저장해 둔 것. */
export interface Shelf {
  glazes: Glaze[];
  materials: Material[];
}

const LOOK: PlainGlaze = { name: "", color: "#ffffff", gloss: 0.9, opacity: 0.6, breaking: 0.3, speckle: 0, crackle: 0 };

function ingredients(value: unknown, materials: Material[]): Ingredient[] {
  if (value === undefined || value === null) return [];
  if (!isRecord(value)) throw new Error("배합은 {원료 이름: 양} 형식으로 주세요");
  return Object.entries(value).map(([name, amount]) => {
    const material = findMaterial(name, materials);
    if (!material) {
      const names = [...materials, ...MATERIALS.flatMap(({ items }) => items)].map((one) => one.name);
      throw new Error(`'${name}' 원료가 없습니다. 있는 원료: ${names.join(", ")}`);
    }
    if (typeof amount !== "number" || !(amount >= 0)) throw new Error(`${name}의 양은 0 이상의 숫자여야 합니다`);
    return { material, amount };
  });
}

/** 이름을 주면 그 유약에서 시작해 함께 준 값만 바꾼다. */
export function glazeFrom(wanted: unknown, shelf: Shelf): Glaze {
  const { name, base, additions, ...look }: Args = typeof wanted === "string" ? { name: wanted } : isRecord(wanted) ? wanted : {};
  if (typeof name !== "string") throw new Error("glaze에 유약 이름을 주거나 {name, base, additions}로 배합을 정해 주세요");
  const known = [...shelf.glazes, ...GLAZES].find((glaze) => glaze.name === name);
  if (base !== undefined || additions !== undefined) {
    if (Object.keys(look).length) throw new Error("배합으로 만든 유약의 색과 광택은 계산되므로 color 등을 함께 줄 수 없습니다");
    const old: Recipe = known && isMixed(known) ? known.recipe : { base: [], additions: [] };
    const recipe = {
      base: base === undefined ? old.base : ingredients(base, shelf.materials),
      additions: additions === undefined ? old.additions : ingredients(additions, shelf.materials),
    };
    if (!totalOf(recipe.base)) throw new Error("base에 기본 배합을 {원료: %}로 주세요");
    return { name, recipe, samples: known && isMixed(known) ? carried(known, recipe) : [] };
  }
  if (known && !Object.keys(look).length) return known;
  if (known && isMixed(known)) throw new Error(`'${name}'은(는) 배합으로 만든 유약이라 색을 직접 바꿀 수 없습니다. base나 additions를 바꾸거나 다른 이름을 쓰세요`);
  if (!known && typeof look.color !== "string") {
    throw new Error(`'${name}' 유약이 없습니다. 있는 유약: ${[...GLAZES, ...shelf.glazes].map((g) => g.name).join(", ")}. 새로 만들려면 base에 배합을 주세요`);
  }
  return merge<PlainGlaze>(known ?? { ...LOOK, name }, look);
}

function merge<T extends object>(base: T, patch: Args): T {
  const unknown = Object.keys(patch).find((key) => !(key in base));
  if (unknown) throw new Error(`${unknown}은(는) 모르는 값입니다. 쓸 수 있는 값: ${Object.keys(base).join(", ")}`);
  return { ...base, ...patch };
}

export function layerFrom(args: Args): Layer {
  const thicknessMm = numberArg(args, "thicknessMm");
  if (thicknessMm !== undefined) return { type: "measured", thicknessMm };
  const [specificGravity, seconds, times] = ["specificGravity", "dipSeconds", "dips"].map((key) => numberArg(args, key));
  const usual = DEFAULT_LAYER as Extract<Layer, { type: "dip" }>;
  return { type: "dip", specificGravity: specificGravity ?? usual.specificGravity, seconds: seconds ?? usual.seconds, times: times ?? usual.times };
}

export function coatsFrom(list: unknown[], object: SceneObject, shelf: Shelf): Coat[] {
  return list.map((item, i) => {
    const { glaze, thicknessMm, specificGravity, dipSeconds, dips, ...rest } = isRecord(item) ? item : { glaze: item };
    const base = { ...firstCoat(glazeFrom(glaze, shelf), object), layer: layerFrom({ thicknessMm, specificGravity, dipSeconds, dips }) };
    // 덧입힌 유약의 아래 끝은 담근 선이라 안팎이 같다.
    return merge(i > 0 && rest.area !== "inside" ? { ...base, levelInside: true } : base, rest);
  });
}

const amountsOf = (rows: Ingredient[]) => Object.fromEntries(rows.map(({ material, amount }) => [material.name, amount]));

/** 색이 얼마나, 무엇에 흔들리는지. */
function rangeReport(glaze: MixedGlaze, kiln: Kiln, layer: Layer) {
  const { size, swings, doubt } = outlook(glaze, kiln, layer);
  return {
    colorSwing: size,
    estimateError: { size: doubt.size, [doubt.low.label]: doubt.low.color, [doubt.high.label]: doubt.high.color },
    colorSwingBy: swings.map(({ cause, low, high, gap }) => ({ cause, [low.label]: low.color, [high.label]: high.color, deltaE: Math.round(gap) })),
  };
}

/** 배합에서 계산한 값과 짐작한 모습. */
export function glazeReport(glaze: Glaze, kiln: Kiln, layer: Layer) {
  if (!isMixed(glaze)) return glaze;
  const fired = fire(glaze, kiln.firing, kiln.clay);
  const { analysis, melt, surface, notes, expansion, basis } = fired.report;
  const raw = rawThickness(layer);
  const { unity } = analysis;
  return {
    name: glaze.name,
    base: amountsOf(glaze.recipe.base),
    additions: amountsOf(glaze.recipe.additions),
    unity: unity && Object.fromEntries([...FLUXES, ...OXIDES].filter((key) => unity[key] >= 0.0005).map((key) => [key, unity[key]])),
    silicaToAlumina: Number.isFinite(analysis.ratio) ? analysis.ratio : null,
    expansion: { glaze: expansion, clay: kiln.clay.expansion },
    estimate: {
      basis: { own: "구운 시편으로 보정한 색", near: "비슷한 배합의 시편으로 맞춘 색", guess: "배합에서 추정한 색" }[basis],
      ...rangeReport(glaze, kiln, layer),
      thicknessMm: raw,
      color: lookOf(glaze, kiln, layer).color,
      colorsByThicknessMm: Object.fromEntries([0.3, 0.6, 1, 1.4].map((mm) => [mm, lookOf(glaze, kiln, { type: "measured", thicknessMm: mm }).color])),
      melt: meltName(melt),
      surface,
      runsMm: flowOf(fired, raw),
      notes,
    },
  };
}

export function coatReport({ glaze, layer, ...rest }: Coat, kiln: Kiln) {
  const sticks = isMixed(glaze) && reachesFloor({ glaze, layer, ...rest }, fire(glaze, kiln.firing, kiln.clay));
  return { glaze: glazeReport(glaze, kiln, layer), ...rest, ...(sticks && { warning: "흘러내려 판에 붙을 수 있습니다" }) };
}

function choice<T extends string>(args: Args, key: string, options: readonly { value: T; label: string }[]): T | undefined {
  const wanted = textArg(args, key);
  if (wanted === undefined) return undefined;
  const found = options.find(({ value, label }) => value === wanted || label === wanted);
  if (!found) throw new Error(`${key}는 ${options.map(({ value, label }) => `${value}(${label})`).join(", ")} 중 하나여야 합니다`);
  return found.value;
}

/** 준 값만 바꾼 소성. */
export function firingFrom(args: Args, old: Firing, named: (firing: Firing) => string): Firing {
  const next: Firing = {
    ...old,
    peakC: numberArg(args, "peakC") ?? old.peakC,
    atmosphere: choice(args, "atmosphere", ATMOSPHERES) ?? old.atmosphere,
    holdMinutes: numberArg(args, "holdMinutes") ?? old.holdMinutes,
    cooling: choice(args, "cooling", COOLINGS) ?? old.cooling,
  };
  // 이름을 지은 가마는 온도를 바꾸어도 같은 가마다.
  return { ...next, name: textArg(args, "name") ?? (old.name === named(old) ? named(next) : old.name) };
}

export const firingReport = ({ cones, ...firing }: Firing) => {
  const habit = habitText({ ...firing, cones });
  return tidy({ ...firing, cone: coneOf({ ...firing, cones }), ...(habit && { kilnHabit: habit }) }) as object;
};
