import assert from "node:assert/strict";
import { test } from "node:test";
import type { Clay, Firing, MixedGlaze, Oxides, Recipe } from "../src/bridge/model";
import { analyse, blend, expansion, MOLAR, OXIDES, viscosity, type Amounts, type Analysis } from "../src/features/glaze/chemistry";
import { baume, fire, flowOf, isMixed, layered, linear, rawThickness, seenThrough, waterFor } from "../src/features/glaze/fired";
import { coneOf, habitOf, heatwork } from "../src/features/glaze/firing";
import { GLAZES, recipeOf } from "../src/features/glaze/glazes";
import { carried, lenders, similarity } from "../src/features/glaze/similar";
import { lab, outlook } from "../src/features/glaze/swing";
import { MATERIALS } from "../src/features/glaze/materials";
import { readSpot, referenceProblem, spotProblem, trueColor, type Spot } from "../src/features/glaze/spot";

const near = (actual: number, expected: number, within: number, what = "") =>
  assert.ok(Math.abs(actual - expected) <= within, `${what} ${actual} ≠ ${expected} ± ${within}`);

const PORCELAIN = "#eeeae1";
const clay: Clay = {
  presetId: null, name: "백자", dryingRate: 0.05, firingRate: 0.1, densityGPerCm3: 1.8, firedColor: PORCELAIN, expansion: 6.64, source: "example",
};
const kiln = (patch: Partial<Firing> = {}): Firing => ({ name: "", peakC: 1250, atmosphere: "reduction", holdMinutes: 30, cooling: "normal", ...patch });
const glaze = (recipe: Recipe): MixedGlaze => ({ name: "시험", recipe, samples: [] });
const named = (name: string) => GLAZES.find((one) => one.name === name) as MixedGlaze;
/** 두께 raw로 입힌 색의 [빨강, 초록, 파랑]. */
const color = (one: MixedGlaze, firing: Firing, raw = 0.8) => linear(seenThrough(fire(one, firing, clay), PORCELAIN, raw));

test("칼리장석의 제게르식은 1 K2O · 1 Al2O3 · 6 SiO2", () => {
  const { unity, ratio } = analyse(recipeOf({ 칼리장석: 100 }));
  near(unity!.K2O, 1, 1e-9);
  near(unity!.Al2O3, 1, 0.005);
  near(unity!.SiO2, 6, 0.01);
  near(ratio, 6, 0.01);
});

test("논문의 청자 배합에서 분석한 조성이 나온다", () => {
  // Hidaka 외 2012: 표 I의 원료로 만든 유약 C를 표 II에서 XRF로 쟀다.
  const row = (name: string, amount: number, oxides: Oxides) => ({ material: { name, note: "", oxides }, amount });
  const recipe: Recipe = {
    base: [
      row("장석", 46, { SiO2: 67.32, Al2O3: 17.45, CaO: 0.1, MgO: 0.11, K2O: 10.76, Na2O: 3.08 }),
      row("석회석", 14, { SiO2: 0.1, Al2O3: 0.02, CaO: 55.4, MgO: 0.39 }),
      row("하동카올린", 10, { SiO2: 45.7, Al2O3: 37.1, CaO: 1.64, MgO: 0.42, K2O: 0.49, Na2O: 0.72 }),
      row("규석", 30, { SiO2: 99.4, Al2O3: 0.3, CaO: 0.03 }),
    ],
    additions: [row("산화철", 1, { Fe2O3: 100 })],
  };
  const { weight, loss } = analyse(recipe);
  near(weight.SiO2, 71.6, 1.5, "SiO2");
  near(weight.Al2O3, 13.6, 1.5, "Al2O3");
  near(weight.CaO, 8.41, 0.5, "CaO");
  near(weight.Na2O, 1.58, 0.2, "Na2O");
  near(weight.Fe2O3, 1.37, 0.4, "Fe2O3");
  assert.ok(loss > 0.06 && loss < 0.09);
});

test("기본 배합의 합이 100이 아니어도 비율로 센다", () => {
  const half = analyse(recipeOf({ 칼리장석: 25, 규석: 25 }, { 산화철: 2 }));
  const full = analyse(recipeOf({ 칼리장석: 50, 규석: 50 }, { 산화철: 2 }));
  for (const key of OXIDES) near(half.weight[key], full.weight[key], 1e-9, key);
});

test("점성은 원문의 검산 예제와 같은 계수로 구한다", () => {
  // Giordano 외 2008 표 2의 안산암. 원문에는 물 2%가 들어 있고 1273 K에서 3.67이다.
  const wt = { SiO2: 62.4, TiO2: 0.55, Al2O3: 20.01, MgO: 3.22, CaO: 9.08, Na2O: 3.52, K2O: 0.93, P2O5: 0.12 };
  const melt = (water: number) => {
    const moles = Object.entries(wt).map(([key, value]) => [key, value / MOLAR[key as keyof typeof wt]] as const);
    const total = moles.reduce((sum, [, n]) => sum + n, water / 18.015);
    const m = Object.fromEntries(moles.map(([key, n]) => [key, (n / total) * 100])) as Record<keyof typeof wt, number>;
    const h = (water / 18.015 / total) * 100;
    const nk = m.Na2O + m.K2O;
    const [st, ta] = [m.SiO2 + m.TiO2, m.TiO2 + m.Al2O3];
    const b = 159.6 * st - 173.3 * m.Al2O3 + 72.1 * m.P2O5 + 75.7 * m.MgO - 39 * m.CaO - 84.1 * (m.Na2O + h) + 141.5 * (h + Math.log(1 + h))
      - 2.43 * st * m.MgO - 0.91 * (m.SiO2 + ta + m.P2O5) * (nk + h) + 17.6 * m.Al2O3 * nk;
    const c = 2.75 * m.SiO2 + 15.7 * ta + 8.3 * m.MgO + 10.2 * m.CaO - 12.3 * nk - 99.5 * Math.log(1 + h)
      + 0.3 * (m.Al2O3 + m.MgO + m.CaO - m.P2O5) * (nk + h);
    return { m, eta: -4.55 + b / (1273 - c) };
  };
  near(melt(2).eta, 3.67, 0.05);
  const dry = melt(0);
  const mole = Object.fromEntries(OXIDES.map((key) => [key, dry.m[key as keyof typeof wt] ?? 0])) as Amounts;
  near(viscosity({ mole } as Analysis, 1273 - 273.15), dry.eta, 1e-9);
});

test("알칼리가 많으면 열팽창이 크고 빙렬이 생긴다", () => {
  const soda = recipeOf({ 소다장석: 85, 석회석: 15 });
  const lime = recipeOf({ 부여장석: 35, 카올린: 20, 규석: 25, 석회석: 20 });
  assert.ok(expansion(analyse(soda)) > expansion(analyse(lime)));
  assert.ok(fire(glaze(soda), kiln(), clay).crackle > 0);
  assert.equal(fire(glaze(lime), kiln(), clay).crackle, 0);
});

test("원료의 산화물 합은 100%를 넘지 않는다", () => {
  for (const { name, oxides } of MATERIALS.flatMap(({ items }) => items)) {
    const total = Object.values(oxides).reduce((a, b) => a + b, 0);
    assert.ok(total > 40 && total <= 101, `${name} ${total}`);
    assert.ok(Object.keys(oxides).every((key) => key in MOLAR), name);
  }
});

test("예시 유약은 기본 가마에서 알맞게 녹는다", () => {
  for (const one of GLAZES.filter(isMixed)) {
    const { melt } = fire(one, kiln(), clay).report;
    assert.ok(melt !== "under", `${one.name} ${melt}`);
  }
  assert.ok(fire(named("무광 백유"), kiln(), clay).gloss < 0.3);
  assert.ok(fire(named("투명유"), kiln(), clay).gloss > 0.8);
});

test("온도가 낮거나 융제가 없으면 덜 녹는다", () => {
  assert.equal(fire(named("투명유"), kiln({ peakC: 1080 }), clay).report.melt, "under");
  assert.equal(fire(glaze(recipeOf({ 카올린: 100 })), kiln(), clay).report.melt, "under");
  assert.equal(fire(glaze(recipeOf({ 규석: 100 })), kiln({ peakC: 1300 }), clay).report.melt, "under");
  const frit = glaze(recipeOf({ "프릿 3124": 90, 카올린: 10 }));
  assert.notEqual(fire(frit, kiln({ peakC: 1060 }), clay).report.melt, "under");
});

test("철은 환원에서 푸르고 산화에서 누렇다", () => {
  const [r, g, b] = color(named("청자유"), kiln());
  assert.ok(g > r && b > r, `환원 ${[r, g, b]}`);
  const [r2, g2, b2] = color(named("청자유"), kiln({ atmosphere: "oxidation" }));
  assert.ok(r2 > g2 && g2 > b2, `산화 ${[r2, g2, b2]}`);
  assert.ok(Math.max(...color(named("흑유"), kiln())) < 0.03);
});

test("동은 산화에서 녹색, 환원에서 붉은색", () => {
  const [r, g] = color(named("동유"), kiln({ atmosphere: "oxidation" }));
  assert.ok(g > r);
  const [r2, g2, b2] = color(named("진사"), kiln());
  assert.ok(r2 > 2 * g2 && r2 > 2 * b2);
});

test("두꺼울수록 짙다", () => {
  for (const name of ["청자유", "철유", "청유", "진사"]) {
    const sums = [0.2, 0.5, 0.9, 1.4].map((raw) => color(named(name), kiln(), raw).reduce((a, b) => a + b));
    assert.ok(sums.every((sum, i) => i === 0 || sum < sums[i - 1]), `${name} ${sums}`);
  }
});

test("층의 반사율은 두께의 양 끝에서 바탕과 무한 두께로 간다", () => {
  near(layered(0.4, 1, 2, 1e-6), 0.4, 1e-3);
  // 무한히 두꺼운 층: 1 + K/S − √((K/S)² + 2K/S)
  near(layered(0.4, 1, 2, 50), 1.5 - Math.sqrt(1.25), 1e-6);
  // 흩뜨리지 않으면 두 번 지나며 먹힌다.
  near(layered(0.8, 1, 0, 0.5), 0.8 * Math.exp(-1), 2e-3);
});

test("농도, 시간, 횟수가 늘면 두꺼워진다", () => {
  const dip = (specificGravity: number, seconds: number, times: number) => rawThickness({ type: "dip", specificGravity, seconds, times });
  near(dip(1.45, 3, 1), 0.75, 0.02);
  assert.ok(dip(1.55, 3, 1) > dip(1.45, 3, 1) && dip(1.45, 6, 1) > dip(1.45, 3, 1) && dip(1.45, 3, 2) > dip(1.45, 3, 1));
  near(baume(1.45), 45, 1e-9);
  const water = waterFor(1000, 1.45);
  near((1000 + water) / (1000 / 2.6 + water), 1.45, 1e-9);
});

test("흘러내림은 온도, 유지 시간, 두께에 따라 는다", () => {
  const flow = (firing: Firing, raw = 0.8) => flowOf(fire(named("흑유"), firing, clay), raw);
  assert.ok(flow(kiln({ peakC: 1290 })) > flow(kiln()));
  assert.ok(flow(kiln({ holdMinutes: 90 })) > flow(kiln()));
  near(flow(kiln(), 1) / flow(kiln(), 0.5), 4, 1e-6);
});

test("유지 시간이 없으면 콘 표의 온도에서 그 콘이 눕는다", () => {
  for (const [peakC, cone] of [[1222, "6"], [1249, "8"], [1285, "10"], [1031, "05"]] as const) {
    assert.equal(coneOf(kiln({ peakC, holdMinutes: 0 })), cone);
  }
  assert.equal(coneOf(kiln({ peakC: 1222, holdMinutes: 60 })), "8");
});

test("선 배합의 양 끝은 두 배합 그대로이고 가운데는 반씩이다", () => {
  const [a, b] = [recipeOf({ 칼리장석: 50, 규석: 50 }, { 산화철: 2 }), recipeOf({ 칼리장석: 30, 석회석: 30 })];
  const mid = blend([{ recipe: a, share: 1 }, { recipe: b, share: 1 }]);
  const amounts = Object.fromEntries([...mid.base, ...mid.additions].map(({ material, amount }) => [material.name, amount]));
  assert.deepEqual(amounts, { 칼리장석: 50, 규석: 25, 석회석: 25, 산화철: 1 });
  assert.deepEqual(blend([{ recipe: a, share: 1 }, { recipe: b, share: 0 }]), a);
});

test("시편을 넣으면 그 두께에서 그 색이 나오고 다른 소성에는 쓰지 않는다", () => {
  const thin = { thicknessMm: 0.4, color: "#c3d2c6", clayColor: PORCELAIN, firing: kiln() };
  const thick = { ...thin, thicknessMm: 1, color: "#8fb0a2" };
  const tested = { ...named("청자유"), samples: [thin, thick] };
  const fired = fire(tested, kiln(), clay);
  assert.equal(fired.report.basis, "own");
  for (const { thicknessMm, color: wanted } of [thin, thick]) {
    linear(seenThrough(fired, PORCELAIN, thicknessMm)).forEach((v, i) => near(Math.sqrt(v), Math.sqrt(linear(wanted)[i]), 0.03));
  }
  assert.equal(fire(tested, kiln({ atmosphere: "oxidation" }), clay).report.basis, "guess");
  assert.equal(fire(tested, kiln({ peakC: 1200 }), clay).report.basis, "guess");
});

const LAYER = { type: "measured", thicknessMm: 0.8 } as const;
const withIron = (amount: number): Recipe => {
  const { base, additions } = named("청자유").recipe;
  return { base, additions: additions.map((row) => ({ ...row, amount })) };
};
/** 짐작보다 누렇게 나온 청자 시편. */
const tested: MixedGlaze = {
  ...named("청자유"),
  samples: [0.5, 0.8, 1.1].map((thicknessMm, i) => ({ thicknessMm, color: ["#cfc9a4", "#bdb482", "#aa9f66"][i], clayColor: PORCELAIN, firing: kiln() })),
};

test("비슷한 배합일수록 시편을 많이 따르고 다른 발색에는 쓰지 않는다", () => {
  const warmth = (one: MixedGlaze) => {
    const [r, , b] = color(one, kiln());
    return r / b;
  };
  const shift = (amount: number) => {
    const recipe = withIron(amount);
    const next: MixedGlaze = { name: "고친 것", recipe, samples: carried(tested, recipe) };
    return [warmth(next) / warmth(glaze(recipe)), fire(next, kiln(), clay).report.basis] as const;
  };
  const [near1, basis] = shift(1.7);
  const [near2] = shift(2.1);
  assert.equal(basis, "near");
  assert.ok(near1 > near2 && near2 > 1.02, `${near1} ${near2}`);
  assert.equal(shift(8)[1], "guess");
  assert.ok(similarity(named("청유").recipe, named("투명유").recipe) < 0.01);
  near(similarity(withIron(1.5), named("청자유").recipe), 1, 1e-9);
});

test("빌린 시편으로 맞춘 색은 짐작과 시편 사이에 놓인다", () => {
  const grounds = [PORCELAIN, "#c79a78", "#5a3a2a"];
  const yellow = ["#cfc9a4", "#bdb482"];
  const wrong = ["#3f6fb0", "#9c4a3a", "#f0ece0", "#2a2018"];
  for (const ground of grounds) {
    for (const colors of [yellow, ...wrong.map((one) => [one, one])]) {
      const samples = [0.4, 0.8].map((thicknessMm, i) => ({ thicknessMm, color: colors[i], clayColor: ground, firing: kiln() }));
      const from = { ...named("청자유"), samples };
      const recipe = withIron(1.8);
      const next: MixedGlaze = { name: "고친 것", recipe, samples: carried(from, recipe) };
      const at = (one: MixedGlaze) => linear(seenThrough(fire(one, kiln(), clay), ground, 0.8)).map(Math.sqrt);
      const [guess, got, seen] = [at(glaze(recipe)), at(next), linear(colors[1]).map(Math.sqrt)];
      got.forEach((v, i) => {
        const [low, high] = [Math.min(guess[i], seen[i]), Math.max(guess[i], seen[i])];
        assert.ok(v > low - 0.05 && v < high + 0.05, `${ground} ${colors} ${i}: ${guess[i]} ${v} ${seen[i]}`);
      });
    }
  }
});

test("배합을 되돌리면 시편이 제 것으로 돌아온다", () => {
  const recipe = withIron(1.7);
  const moved: MixedGlaze = { name: "고친 것", recipe, samples: carried(tested, recipe) };
  assert.ok(moved.samples.every(({ of }) => of?.name === "청자유"));
  assert.deepEqual(carried(moved, tested.recipe), tested.samples);
});

test("저장한 유약에서 비슷한 시편만 겹치지 않게 빌린다", () => {
  const one = glaze(withIron(1.7));
  assert.equal(lenders(one, kiln(), [tested, tested, named("청유")]).length, 3);
  assert.equal(lenders(one, kiln({ atmosphere: "oxidation" }), [tested]).length, 0);
  assert.equal(lenders({ ...one, samples: carried(tested, one.recipe) }, kiln(), [tested]).length, 0);
});

test("시편이 있으면 추정 오차가 줄고, 시편과 두께가 멀면 다시 는다", () => {
  const doubt = (one: MixedGlaze, raw: number) => fire(one, kiln(), clay).report.doubt(raw);
  const recipe = withIron(1.8);
  const nearby: MixedGlaze = { name: "고친 것", recipe, samples: carried(tested, recipe) };
  assert.ok(doubt(tested, 0.8) < doubt(nearby, 0.8) && doubt(nearby, 0.8) < doubt(named("청자유"), 0.8));
  assert.ok(doubt(tested, 2) > doubt(tested, 0.8));
  const missed = (one: MixedGlaze) => outlook(one, { firing: kiln(), clay }, LAYER).doubt.gap;
  assert.ok(missed(tested) < missed(named("청자유")) / 2);
});

test("진사는 분위기에, 투명유는 거의 아무것에도 흔들리지 않는다", () => {
  const see = (name: string, firing = kiln()) => outlook(named(name), { firing, clay }, LAYER);
  const copper = see("진사");
  assert.equal(copper.swings[0].cause, "분위기");
  assert.equal(copper.size, "큼");
  assert.equal(see("투명유").size, "작음");
  // 온도는 색보다 흘러내림을 바꾼다.
  const [cool, hot] = see("흑유").swings.find(({ cause }) => cause === "가마 안 온도")!.flowMm;
  assert.ok(hot > cool);
});

test("흰색과 검은색의 CIELAB 값", () => {
  near(lab([1, 1, 1])[0], 100, 0.01);
  near(lab([1, 1, 1])[1], 0, 0.1);
  near(lab([0, 0, 0])[0], 0, 0.01);
});

test("콘 기록에서 가마의 버릇을 찾아 받는 열을 고친다", () => {
  const record = (top: string, bottom: string | null) => ({ date: "2026-12-31", peakC: 1260, holdMinutes: 0, top, middle: null, bottom });
  const cool = kiln({ name: "1호", peakC: 1260, holdMinutes: 0, cones: [record("8", "7")] });
  const habit = habitOf(cool)!;
  near(habit.offsetC, -16, 1e-9);
  near(habit.spreadC!, 5, 1e-9);
  near(heatwork({ ...cool, peakC: 1280 }), 1264, 1e-9);
  assert.equal(coneOf(cool), "7");
  assert.equal(habitOf(kiln()), null);
  assert.equal(habitOf({ cones: [record("9", null)] })!.spreadC, null);
});

test("시편을 구운 뒤에 콘을 적어도 같은 가마의 시편은 계속 쓰인다", () => {
  const firing = kiln({ name: "1호" });
  const mine = { ...tested, samples: tested.samples.map((sample) => ({ ...sample, firing })) };
  const later = { ...firing, cones: [{ date: "2026-12-31", peakC: 1250, holdMinutes: 30, top: "6", middle: null, bottom: null }] };
  assert.equal(fire(mine, later, clay).report.basis, "own");
});

/** 왼쪽은 기준, 오른쪽은 유약인 사진. light는 조명의 색이고, shine이면 유약의 1/4이 하얗게 번쩍인다. */
function photograph(reflectance: number, glazeColor: string, light: number[], shine = false) {
  const [width, height] = [80, 40];
  const data = new Uint8ClampedArray(width * height * 4).fill(255);
  const bytes = (values: number[]) => values.map((v) => Math.round((v <= 0.0031308 ? v * 12.92 : 1.055 * Math.min(1, v) ** (1 / 2.4) - 0.055) * 255));
  const left = bytes(light.map((v) => v * reflectance));
  const right = bytes(linear(glazeColor).map((v, i) => v * light[i]));
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const wet = shine && x > 40 && x % 4 === 0;
      data.set(wet ? [255, 255, 255] : x < 40 ? left : right, (y * width + x) * 4);
    }
  }
  return { data, width, height };
}
const LEFT: Spot = { x: 20, y: 20, radius: 12 };
const RIGHT: Spot = { x: 60, y: 20, radius: 12 };

test("노란 조명과 어두운 사진에서도 시편의 색을 되찾는다", () => {
  for (const [kind, reflectance] of [["paper", 0.88], ["gray", 0.18]] as const) {
    for (const light of [[1, 0.8, 0.5], [0.4, 0.45, 0.55]]) {
      for (const wanted of ["#8fb0a2", "#8a2a30", "#3b2a22"]) {
        const picture = photograph(reflectance, wanted, light, true);
        const [base, seen] = [readSpot(picture, LEFT)!, readSpot(picture, RIGHT)!];
        assert.equal(referenceProblem(base), null);
        assert.equal(spotProblem(seen), null);
        const got = trueColor(seen, base, kind);
        linear(got).forEach((v, i) => near(Math.sqrt(v), Math.sqrt(linear(wanted)[i]), 0.02, `${kind} ${wanted} ${got}`));
      }
    }
  }
});

test("하얗게 날아간 기준과 사진 밖은 알아챈다", () => {
  const picture = photograph(0.88, "#8fb0a2", [1.4, 1.4, 1.4]);
  assert.ok(referenceProblem(readSpot(picture, LEFT)!));
  assert.ok(referenceProblem(readSpot(photograph(0.88, "#8fb0a2", [0.01, 0.01, 0.01]), LEFT)!));
  assert.equal(readSpot(picture, { x: 500, y: 20, radius: 5 }), null);
});
