import type { Clay, Coat, Firing, Glaze, Layer, MixedGlaze, Recipe, Sample } from "../../bridge/model";
import { analyse, expansion, viscosity, type Analysis } from "./chemistry";
import { coneOf, heatwork, isReduced, REDUCED, soakSeconds } from "./firing";
import { ALIKE, isOwn, likeness, sampleApplies } from "./similar";

export type Rgb = [number, number, number];

/** 구운 유약 층. 색은 두께에서 나온다. */
export interface Fired {
  /** 1mm마다 빛을 먹는 정도와 흩뜨리는 정도(Kubelka–Munk). */
  absorb: Rgb;
  scatter: Rgb;
  /** 굽기 전 두께 1mm가 구운 뒤 남는 두께. */
  shrink: number;
  gloss: number;
  /** 모서리에서 물러나고 오목한 곳에 고이는 정도. */
  drain: number;
  crackle: number;
  /** 굽기 전 두께 1mm일 때 흘러내리는 길이. 두께의 제곱에 비례한다. */
  flowMm: number;
  report: Report;
}

export interface Report {
  analysis: Analysis;
  /** log10(Pa·s) */
  viscosity: number;
  expansion: number;
  melt: "under" | "stiff" | "mature" | "fluid";
  surface: "건조" | "무광" | "반광" | "유광";
  notes: string[];
  /** 색의 근거. 이 배합의 시편, 비슷한 배합의 시편, 조성에서 한 짐작. */
  basis: "own" | "near" | "guess";
  /** 이 두께(굽기 전 mm)에서 흡수와 산란이 벗어날 수 있는 정도(자연로그). */
  doubt(raw: number): number;
  /** 식히는 동안의 분위기에 색이 뒤집힐 수 있는 진사 같은 유약. */
  fickle: boolean;
}

export const BASIS = { own: "시편 보정됨", near: "비슷한 시편으로 맞춤", guess: "추정" } as const;

export const isMixed = (glaze: Glaze): glaze is MixedGlaze => "recipe" in glaze;

const clamp = (value: number, low = 0, high = 1) => Math.min(high, Math.max(low, value));
const ramp = (value: number, from: number, to: number) => {
  const t = clamp((value - from) / (to - from));
  return t * t * (3 - 2 * t);
};
const rgb = (of: (channel: number) => number): Rgb => [of(0), of(1), of(2)];

export const linear = (hex: string): Rgb =>
  rgb((i) => {
    const v = parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
export const hexOf = (color: Rgb) =>
  `#${color
    .map((v) => Math.round(clamp(v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055) * 255).toString(16).padStart(2, "0"))
    .join("")}`;

/** 바탕 위에 유약 한 층을 얹은 반사율. 셰이더의 `layered`와 같은 식이다. */
export function layered(ground: number, absorb: number, scatter: number, mm: number): number {
  const s = Math.max(scatter, 1e-3);
  const a = 1 + absorb / s;
  const b = Math.sqrt(Math.max(a * a - 1, 1e-6));
  const x = Math.min(b * s * mm, 20);
  const coth = 1 / Math.tanh(Math.max(x, 1e-4));
  return clamp((1 - ground * (a - b * coth)) / (a - ground + b * coth));
}

/** 두께가 raw(굽기 전 mm)인 평평한 면의 색. */
export const colorOn = ({ absorb, scatter, shrink }: Pick<Fired, "absorb" | "scatter" | "shrink">, ground: string, raw: number): Rgb => {
  const under = linear(ground);
  return rgb((i) => layered(under[i], absorb[i], scatter[i], raw * shrink));
};
export const seenThrough = (fired: Fired, ground: string, raw: number): string => hexOf(colorOn(fired, ground, raw));

const SOLID = 2.6;
/** 마른 유약 층에서 알갱이가 차지하는 부피. */
const PACKED = 0.55;

/** 굽기 전 유약 두께. 초벌 기물이 물을 빨아들여 층이 쌓이는 여과식에, 흔히 쓰는 농도에서 0.75mm가 되는 상수를 쓴다. */
export function rawThickness(layer: Layer): number {
  if (layer.type === "measured") return layer.thicknessMm;
  const solid = clamp((layer.specificGravity - 1) / (SOLID - 1), 0.01, PACKED - 0.05);
  const once = 0.424 * Math.sqrt(layer.seconds / (PACKED / solid - 1));
  // 이미 젖은 층 위에는 덜 붙는다.
  return once * (1 + 0.7 * (layer.times - 1));
}

/** 이 넓이에 이 두께로 묻는 마른 유약(g). */
export const dryOn = (cm2: number, mm: number) => (cm2 * mm * PACKED * SOLID) / 10;

/** 이만큼 갠 유약물의 부피(L). */
export const slurryLiters = (dryG: number, specificGravity: number) => (dryG + waterFor(dryG, specificGravity)) / specificGravity / 1000;

/** 비중을 물보다 무거운 액체의 보메 도수로. */
export const baume = (specificGravity: number) => 145 - 145 / specificGravity;

/** 마른 유약을 이 비중으로 맞추는 데 드는 물(g). */
export const waterFor = (dryG: number, specificGravity: number) => (dryG * (1 - specificGravity / SOLID)) / (specificGravity - 1);

/** 산화물 1%(구운 유약 무게)가 1mm에서 먹는 빛. 흔히 알려진 발색에 맞춘 추정 값이다. */
const HUES = {
  ferric: [0.05, 0.14, 0.4],
  ferrous: [0.62, 0.27, 0.35],
  dark: [0.36, 0.42, 0.46],
  copperGreen: [1.15, 0.28, 0.62],
  copperRed: [0.25, 7.5, 5.5],
  cobalt: [4.2, 2.3, 0.28],
  manganese: [0.3, 0.55, 0.38],
  chrome: [1.5, 0.4, 1.2],
  chromeTin: [0.3, 3.2, 1.8],
  nickel: [0.7, 0.65, 1],
} satisfies Record<string, Rgb>;

function colorants({ weight: w, unity }: Analysis, reduced: number) {
  const absorb: Rgb = [0.012, 0.012, 0.016];
  const add = (hue: Rgb, amount: number) => hue.forEach((v, i) => (absorb[i] += v * Math.max(0, amount)));
  const iron = w.Fe2O3;
  // 철이 적으면 환원에서 푸르고, 많으면 분위기와 상관없이 검어진다.
  const blue = reduced * (1 - 0.85 * ramp(iron, 2.5, 7));
  add(HUES.ferric, iron * (1 - blue));
  add(HUES.ferrous, iron * blue);
  add(HUES.dark, Math.max(0, iron - 5 + 0.6 * reduced) ** 2);
  // 티탄은 철의 색을 누렇게 당긴다.
  absorb[2] += 0.12 * w.TiO2 * iron;

  // 동은 환원에서 붉어진다. 많으면 간색으로 탁해지고, 주석이 붉은색을 돕는다.
  const red = ramp(reduced, 0.45, 0.85);
  add(HUES.copperGreen, w.CuO * (1 - red));
  add(HUES.copperRed, Math.min(w.CuO, 1.2) * red * (0.75 + 0.25 * ramp(w.SnO2, 0, 1)));
  add(HUES.dark, Math.max(0, w.CuO - 1.2) * red * 3);
  // 알칼리가 많으면 녹색이 하늘색으로 간다.
  if (unity) absorb[2] -= 0.35 * w.CuO * (1 - red) * ramp(unity.Na2O + unity.K2O + unity.Li2O, 0.4, 0.8);

  add(HUES.cobalt, w.CoO);
  add(HUES.manganese, w.MnO * (1 - 0.5 * reduced));
  const pink = ramp(w.SnO2, 1, 4) * (1 - ramp(w.Cr2O3, 0.4, 1));
  add(HUES.chrome, w.Cr2O3 * (1 - pink));
  add(HUES.chromeTin, w.Cr2O3 * pink);
  add(HUES.nickel, w.NiO);
  return rgb((i) => Math.max(0.004, absorb[i]));
}

const MELTS = { under: "덜 녹음", stiff: "뻑뻑하게 녹음", mature: "알맞게 녹음", fluid: "묽게 녹음" } as const;
export const meltName = (melt: Report["melt"]) => MELTS[melt];

/** 짐작한 흡수와 산란이 벗어나는 정도. 1.5배쯤 틀릴 수 있다고 본 어림이다. */
const GUESS = 0.4;
/** 시편의 두께에서도 남는 차이. 사진에서 읽은 색과 잰 두께의 오차다. */
const TESTED = 0.08;

/** 가마가 맞춘 값에서 벗어난 만큼. */
export interface Nudge {
  heatC?: number;
  /** 환원된 정도(0–1)에 더할 값. */
  reduced?: number;
}

/** 배합을 이 가마에서 구운 모습. 조성과 점성은 계산이고, 색과 광택은 거기서 짐작한 값이다. */
function predict(glaze: { recipe: Recipe }, firing: Firing, clay: Clay, { heatC = 0, reduced: draft = 0 }: Nudge = {}): Fired {
  const reduced = clamp(REDUCED[firing.atmosphere] + draft);
  const analysis = analyse(glaze.recipe);
  const { weight: w, unity, ratio, loss } = analysis;
  const heat = heatwork(firing) + heatC;
  const eta = unity ? viscosity(analysis, heat) : 9;
  const boron = unity?.B2O3 ?? 0;
  const reach = 1 + (heat - 1250) / 400;
  // 알루미나나 규산이 너무 많으면 점성과 상관없이 다 녹지 못한다.
  const solids = unity ? Math.max(ramp(unity.Al2O3 / reach, 0.8, 1.5), ramp(unity.SiO2 / reach, 6.5, 10)) : 1;
  const melted = (1 - ramp(eta, 4.7, 5.5)) * (1 - solids);
  const melt = melted < 0.6 ? "under" : eta > 4.35 ? "stiff" : eta > 3.2 ? "mature" : "fluid";

  // Stull의 규산:알루미나 비. 천천히 식히면 결정이 자라 더 무광이 되고, 붕소는 결정을 막는다.
  const slow = { fast: -0.8, normal: 0, slow: 0.9 }[firing.cooling];
  const earths = unity ? unity.CaO + unity.MgO + unity.BaO + unity.SrO : 0;
  const matte = clamp((1 - ramp(ratio - slow, 4.6, 7.2)) * ramp(earths, 0.35, 0.65) * (1 - ramp(boron, 0.1, 0.35)));
  const gloss = clamp((0.95 - 0.85 * matte) * (0.12 + 0.88 * ramp(melted, 0.35, 1)));
  const surface = melted < 0.35 ? "건조" : gloss < 0.3 ? "무광" : gloss < 0.7 ? "반광" : "유광";

  // 유백제는 조금은 유리에 녹고 남은 만큼 빛을 흩뜨린다.
  const white =
    2 * Math.max(0, w.SnO2 - 0.8) + 1.1 * Math.max(0, w.ZrO2 - 0.8) + 0.9 * Math.max(0, w.TiO2 - 1.5) +
    2.2 * matte + 6 * (1 - melted) + 0.12;
  // 규산이 많고 알루미나가 적은 재유에서 인산이 만드는 젖빛 푸른색.
  const milk = ramp(ratio, 9, 13) * ramp(w.P2O5 + 0.4 * w.B2O3, 0.6, 2) * ramp(melted, 0.5, 1) * 1.6;
  // 철이 넘치면 산화 소성에서 표면에 붉은 결정이 뜬다.
  const rust = Math.max(0, w.Fe2O3 - 8.5) * (1 - reduced) * (firing.cooling === "fast" ? 0.3 : 1);
  const scatter: Rgb = [white + 0.3 * milk + 0.9 * rust, white + 0.55 * milk + 0.22 * rust, white + milk + 0.08 * rust];

  const cte = expansion(analysis);
  const misfit = cte / clay.expansion;
  const crackle = melted < 0.6 || misfit <= 1 ? 0 : clamp(0.2 + (misfit - 1) * 3);

  const shrink = (PACKED * SOLID * (1 - loss)) / 2.4;
  // 벽을 타고 내리는 얇은 층의 표면이 최고 온도에 머무는 동안 간 거리.
  const flowMm = melted < 0.6 ? 0 : ((2400 * 9.8 * (shrink * 1e-3) ** 2) / (2 * 10 ** eta)) * soakSeconds(firing) * 1000;

  // 동은 식히는 동안의 분위기에 크게 흔들려 짐작이 더 어긋난다.
  const unsure = isReduced(firing.atmosphere) ? 0.3 * ramp(w.CuO, 0.05, 0.5) : 0;

  const notes: string[] = [];
  if (!unity) notes.push("융제가 없어 유약이 되지 않습니다");
  else if (melt === "under") notes.push(`이 배합은 ${firing.peakC}℃(콘 ${coneOf(firing)})에서 덜 녹을 수 있습니다`);
  if (melt === "fluid") notes.push("아주 묽게 녹습니다. 굽 위로 넉넉히 남기거나 얇게 입히세요");
  if (misfit > 1) notes.push("열팽창이 흙보다 커서 빙렬이 생기기 쉽습니다");
  if (misfit < 0.72) notes.push("열팽창이 흙보다 많이 작아 유약이 벗겨질 수 있습니다");
  if (w.CuO > 0.1 && isReduced(firing.atmosphere)) notes.push("진사색은 식히는 동안의 분위기와 두께에 크게 흔들립니다");
  if (boron > 0.02 || heat < 1180) notes.push("저화도와 붕산 유약의 녹는 정도는 아직 참고용입니다");

  return {
    absorb: colorants(analysis, reduced),
    scatter,
    shrink,
    gloss,
    drain: melted * (0.35 + 0.6 * (1 - ramp(eta, 2.8, 4.6))),
    crackle,
    flowMm,
    report: { analysis, viscosity: eta, expansion: cte, melt, surface, notes, basis: "guess", doubt: () => GUESS + unsure, fickle: unsure > 0 },
  };
}

/** 짐작한 흡수와 산란에 곱할 값의 자연로그. */
interface Fix {
  absorb: Rgb;
  scatter: Rgb;
}

/** 맞출 색. mm는 구운 뒤 두께, weight는 믿는 정도다. */
interface Target {
  color: Rgb;
  ground: Rgb;
  mm: number;
  weight: number;
}

const targetOf = ({ color, clayColor, thicknessMm }: Sample, shrink: number): Target => ({
  color: linear(color),
  ground: linear(clayColor),
  mm: thicknessMm * shrink,
  weight: 1,
});

/** 정한 두께에서 정한 색이 나오도록 채널마다 흡수와 산란을 고친다. 짐작에서 되도록 적게 벗어난다. */
function calibrate(fired: Fired, seen: Target[]): Fix {
  const absorb = [...fired.absorb] as Rgb;
  const scatter = [...fired.scatter] as Rgb;
  for (let i = 0; i < 3; i++) {
    const [k0, s0] = [absorb[i], scatter[i]];
    let [bestK, bestS, least] = [k0, s0, Infinity];
    const cost = (k: number, s: number) =>
      seen.reduce((sum, { color, ground, mm, weight }) => {
        // 어두운 색의 차이도 눈에 보이는 만큼 센다.
        const gap = Math.sqrt(layered(ground[i], k, s, mm)) - Math.sqrt(color[i]);
        return sum + weight * gap * gap;
      }, 0) +
      1e-5 * (Math.log(k / k0) ** 2 + Math.log(s / s0) ** 2);
    for (let step = 0.5; step > 0.004; step /= 4) {
      const [k, s] = [bestK, bestS];
      const span = step === 0.5 ? 14 : 5;
      for (let a = -span; a <= span; a++) {
        for (let b = -span; b <= span; b++) {
          const [tryK, tryS] = [k * Math.exp(a * step), s * Math.exp(b * step)];
          const now = cost(tryK, tryS);
          if (now < least) [bestK, bestS, least] = [tryK, tryS, now];
        }
      }
    }
    absorb[i] = bestK;
    scatter[i] = bestS;
  }
  return {
    absorb: rgb((i) => Math.log(absorb[i] / fired.absorb[i])),
    scatter: rgb((i) => Math.log(scatter[i] / fired.scatter[i])),
  };
}

/**
 * 비슷한 배합의 시편이 이 배합이었다면 나왔을 색.
 * 시편이 제 배합의 짐작보다 밝거나 어두웠던 비율을 비슷한 만큼만 옮긴다. 흡수와 산란을 따로 줄여 옮기면 색상이 틀어진다.
 */
function borrowed(sample: Sample, guess: Fired, recipe: Recipe, clay: Clay): Target {
  const source = predict(sample.of!, sample.firing, clay);
  const { color, ground, mm } = targetOf(sample, guess.shrink);
  const like = likeness(sample, recipe);
  const theirs = colorOn(source, sample.clayColor, sample.thicknessMm);
  const ours = colorOn(guess, sample.clayColor, sample.thicknessMm);
  const dim = (v: number) => Math.max(v, 2e-3);
  return { ground, mm, weight: like, color: rgb((i) => clamp(ours[i] * (dim(color[i]) / dim(theirs[i])) ** like, 0, 0.97)) };
}

function corrected(fired: Fired, fix: Fix): Fired {
  return {
    ...fired,
    absorb: rgb((i) => fired.absorb[i] * Math.exp(fix.absorb[i])),
    scatter: rgb((i) => fired.scatter[i] * Math.exp(fix.scatter[i])),
  };
}

const known = new WeakMap<MixedGlaze, { key: string; fired: Fired; fix: Fix | null }>();

export function fire(glaze: MixedGlaze, firing: Firing, clay: Clay, nudge?: Nudge): Fired {
  const key = [heatwork(firing), firing.peakC, firing.atmosphere, firing.holdMinutes, firing.cooling, firing.name, clay.expansion].join();
  let last = known.get(glaze);
  if (last?.key !== key) {
    last = { key, ...judge(glaze, firing, clay) };
    known.set(glaze, last);
  }
  if (!nudge) return last.fired;
  const moved = predict(glaze, firing, clay, nudge);
  return last.fix ? corrected(moved, last.fix) : moved;
}

function judge(glaze: MixedGlaze, firing: Firing, clay: Clay): { fired: Fired; fix: Fix | null } {
  const guess = predict(glaze, firing, clay);
  const fit = glaze.samples.filter((sample) => sampleApplies(sample, firing));
  const own = fit.filter((sample) => isOwn(sample, glaze.recipe));
  const used = own.length ? own : fit.filter((sample) => likeness(sample, glaze.recipe) >= ALIKE);
  if (!used.length) return { fired: guess, fix: null };
  const like = Math.max(...used.map((sample) => likeness(sample, glaze.recipe)));
  const fix = calibrate(guess, own.length ? own.map((one) => targetOf(one, guess.shrink)) : used.map((one) => borrowed(one, guess, glaze.recipe, clay)));
  const doubt = (raw: number) => {
    // 시편과 두께가 멀수록 덜 믿는다.
    const far = Math.min(...used.map(({ thicknessMm }) => Math.abs(Math.log(raw / thicknessMm))));
    const most = guess.report.doubt(raw);
    return Math.min(most, TESTED + (1 - like) * (most - TESTED) + 0.2 * far);
  };
  return { fired: { ...corrected(guess, fix), report: { ...guess.report, basis: own.length ? "own" : "near", doubt } }, fix };
}

/** 이 두께로 입혔을 때 흘러내리는 길이. */
export const flowOf = (fired: Fired, raw: number) => Math.min(60, fired.flowMm * raw * raw);

/** 구운 유약이 흘러 바닥에 닿을 수 있는지. */
export const reachesFloor = (coat: Coat, fired: Fired) =>
  coat.area !== "inside" && flowOf(fired, rawThickness(coat.layer)) > coat.fromMm;
