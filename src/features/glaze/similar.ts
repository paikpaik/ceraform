import type { Firing, Glaze, MixedGlaze, Recipe, Sample } from "../../bridge/model";
import { analyse, sameRecipe, type Amounts, type Analysis } from "./chemistry";
import { habitOf, isReduced, heatwork } from "./firing";

/**
 * 색이 눈에 띄게 달라지는 만큼의 차이. 이만큼 벌어지면 비슷함이 0.6으로 준다.
 * 발색제와 유백제는 적을수록 조금만 달라도 색이 바뀌므로 [없는 셈 치는 양, 비율의 차이]로 견준다.
 * 시편으로 정한 값이 아니라 흔한 시험편 간격에 맞춘 어림이다.
 */
const COLORING: Partial<Record<keyof Amounts, [number, number]>> = {
  Fe2O3: [0.3, 0.3],
  CuO: [0.1, 0.4],
  CoO: [0.05, 0.4],
  MnO: [0.3, 0.5],
  Cr2O3: [0.05, 0.4],
  NiO: [0.1, 0.4],
  TiO2: [1, 0.4],
  SnO2: [1, 0.4],
  ZrO2: [2, 0.4],
};
/** 제게르식의 차이. */
const BODY: Partial<Record<keyof Amounts, number>> = {
  SiO2: 0.8, Al2O3: 0.12, B2O3: 0.12, Li2O: 0.12, Na2O: 0.18, K2O: 0.18, CaO: 0.18, MgO: 0.12, SrO: 0.15, BaO: 0.12, ZnO: 0.12, P2O5: 0.04,
};
/** 이보다 덜 비슷한 시편은 쓰지 않는다. */
export const ALIKE = 0.3;
const SAME_HEAT = 20;

const known = new WeakMap<Recipe, Analysis>();
const analysed = (recipe: Recipe) => {
  const found = known.get(recipe) ?? analyse(recipe);
  known.set(recipe, found);
  return found;
};

/** 두 배합의 구운 색이 비슷할 만한 정도(0–1). */
export function similarity(a: Recipe, b: Recipe): number {
  const [x, y] = [analysed(a), analysed(b)];
  if (!x.unity || !y.unity) return 0;
  let far = 0;
  for (const [key, [trace, step]] of Object.entries(COLORING) as [keyof Amounts, [number, number]][]) {
    far += (Math.log((x.weight[key] + trace) / (y.weight[key] + trace)) / step) ** 2;
  }
  for (const [key, step] of Object.entries(BODY) as [keyof Amounts, number][]) {
    far += ((x.unity[key] - y.unity[key]) / step) ** 2;
  }
  return Math.exp(-far / 2);
}

/** 같은 가마라면 시편을 구운 뒤에 남긴 콘 기록까지 써서 받은 열을 센다. */
const heatOf = (sample: Sample, firing: Firing) =>
  heatwork(sample.firing.name === firing.name ? { ...sample.firing, cones: firing.cones } : sample.firing);

/** 다른 소성의 시편은 색을 맞추는 데 쓰지 않는다. */
export const sampleApplies = (sample: Sample, firing: Firing) =>
  isReduced(sample.firing.atmosphere) === isReduced(firing.atmosphere) && Math.abs(heatOf(sample, firing) - heatwork(firing)) <= SAME_HEAT;

export const isOwn = ({ of }: Sample, recipe: Recipe) => !of || sameRecipe(of.recipe, recipe);

/** 다른 배합의 시편이 이 배합에도 맞을 정도. */
export const likeness = (sample: Sample, recipe: Recipe) => (isOwn(sample, recipe) ? 1 : similarity(sample.of!.recipe, recipe));

/** 배합이 달라져도 쓸 수 있도록 어느 유약의 시편인지 적는다. */
export const signed = ({ name, recipe, samples }: MixedGlaze): Sample[] =>
  samples.map((sample) => (sample.of ? sample : { ...sample, of: { name, recipe } }));

/** 고친 배합이 이어받을 시편. 제 시편에는 출처를 적지 않는다. */
export const carried = (from: MixedGlaze, recipe: Recipe): Sample[] =>
  signed(from)
    .filter((sample) => likeness(sample, recipe) >= ALIKE)
    .map(({ of, ...sample }) => (sameRecipe(of!.recipe, recipe) ? sample : { ...sample, of }));

const plainly = ({ of: _, ...sample }: Sample) => JSON.stringify([sample.thicknessMm, sample.color, sample.clayColor, sample.firing.peakC, sample.firing.atmosphere]);

/** 저장한 유약에서 빌려 쓸 만한 시편. 비슷한 것부터 늘어놓는다. */
export function lenders({ recipe, samples }: MixedGlaze, firing: Firing, shelf: Glaze[]): Sample[] {
  const have = new Set(samples.map(plainly));
  return shelf
    .flatMap((glaze) => ("recipe" in glaze ? carried(glaze, recipe) : []))
    .filter((sample) => {
      const key = plainly(sample);
      if (have.has(key) || !sampleApplies(sample, firing)) return false;
      have.add(key);
      return true;
    })
    .map((sample) => ({ sample, like: likeness(sample, recipe) }))
    .sort((a, b) => b.like - a.like)
    .map(({ sample }) => sample);
}

/** 가마 안에서 자리마다 다른 온도의 폭(±℃). 기록이 없으면 흔한 값으로 본다. */
export const heatSpread = (firing: Firing) => {
  const habit = habitOf(firing);
  return habit?.spreadC ? Math.max(5, habit.spreadC) : 15;
};
