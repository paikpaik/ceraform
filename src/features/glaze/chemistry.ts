import type { Ingredient, Oxides, Recipe } from "../../bridge/model";

/** 몰 질량(g/mol). 산화물 이름은 파일에도 이대로 남는다. */
export const MOLAR = {
  SiO2: 60.084,
  Al2O3: 101.961,
  B2O3: 69.62,
  Li2O: 29.88,
  Na2O: 61.979,
  K2O: 94.196,
  CaO: 56.077,
  MgO: 40.304,
  SrO: 103.62,
  BaO: 153.326,
  ZnO: 81.38,
  P2O5: 141.944,
  TiO2: 79.866,
  ZrO2: 123.218,
  SnO2: 150.708,
  Fe2O3: 159.688,
  MnO: 70.937,
  CoO: 74.932,
  CuO: 79.545,
  NiO: 74.692,
  Cr2O3: 151.99,
} as const;

export type Oxide = keyof typeof MOLAR;
export const OXIDES = Object.keys(MOLAR) as Oxide[];
/** 제게르식에서 합이 1이 되는 염기. 발색 산화물은 넣지 않는다. */
export const FLUXES: Oxide[] = ["Li2O", "Na2O", "K2O", "CaO", "MgO", "SrO", "BaO", "ZnO"];

/** 숫자를 아래 첨자로 적은 화학식. */
export const formula = (oxide: string) => oxide.replace(/\d/g, (digit) => "₀₁₂₃₄₅₆₇₈₉"[Number(digit)]);

export type Amounts = Record<Oxide, number>;

const amounts = (of: (oxide: Oxide) => number) => Object.fromEntries(OXIDES.map((key) => [key, of(key)])) as Amounts;
const sum = (values: number[]) => values.reduce((total, value) => total + value, 0);
/** 저울에 다는 무게. 적을수록 자세히 적는다. */
export const gramsText = (value: number) => (value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toFixed(2));

export const totalOf = (list: Ingredient[]) => sum(list.map(({ amount }) => amount));
export const oxideTotal = (oxides: Oxides) => sum(Object.values(oxides));

export interface Analysis {
  /** 구운 유약의 무게 비율(%). */
  weight: Amounts;
  /** 제게르식. 염기의 합이 1이다. 염기가 없으면 null. */
  unity: Amounts | null;
  /** 구운 유약의 몰 비율(%). 철은 Fe2O3로 센다. */
  mole: Amounts;
  /** 제게르식의 SiO2 : Al2O3. 알루미나가 없으면 Infinity. */
  ratio: number;
  /** 굽는 동안 날아가는 무게 비율(0–1). */
  loss: number;
}

/** 배합표에서 구운 유약의 조성을 구한다. */
export function analyse({ base, additions }: Recipe): Analysis {
  const share = 100 / (totalOf(base) || 1);
  const all = [...base.map((item) => ({ ...item, amount: item.amount * share })), ...additions];
  const grams = amounts((key) => sum(all.map(({ amount, material }) => (amount * (material.oxides[key] ?? 0)) / 100)));
  const fired = sum(Object.values(grams)) || 1;
  const moles = amounts((key) => grams[key] / MOLAR[key]);
  const flux = sum(FLUXES.map((key) => moles[key]));
  const all_moles = sum(Object.values(moles)) || 1;
  return {
    weight: amounts((key) => (grams[key] / fired) * 100),
    unity: flux > 0 ? amounts((key) => moles[key] / flux) : null,
    mole: amounts((key) => (moles[key] / all_moles) * 100),
    ratio: moles.Al2O3 > 0 ? moles.SiO2 / moles.Al2O3 : Infinity,
    loss: 1 - fired / (totalOf(all) || 1),
  };
}

/**
 * 녹은 유약의 점성 log10(Pa·s).
 * Giordano, Russell, Dingwell (2008), EPSL 271, 123–134의 규산염 용융물 모델.
 * 모델에 없는 염기는 몰 수가 같은 비슷한 산화물로, 붕산은 소다와 규산으로 나눠 센다.
 */
export function viscosity({ mole }: Analysis, celsius: number): number {
  const raw = {
    si: mole.SiO2 + 0.4 * mole.B2O3 + mole.ZrO2 + mole.SnO2,
    ti: mole.TiO2,
    al: mole.Al2O3,
    fe: 2 * mole.Fe2O3 + mole.MnO + mole.CoO + mole.NiO + mole.CuO + 2 * mole.Cr2O3,
    mg: mole.MgO + mole.ZnO,
    ca: mole.CaO + mole.SrO + mole.BaO,
    nk: mole.Na2O + mole.K2O + mole.Li2O + 0.6 * mole.B2O3,
    na: mole.Na2O + mole.Li2O + 0.6 * mole.B2O3,
    p: mole.P2O5,
  };
  const total = raw.si + raw.ti + raw.al + raw.fe + raw.mg + raw.ca + raw.nk + raw.p || 1;
  const [si, ti, al, fe, mg, ca, nk, na, p] = Object.values(raw).map((value) => (value * 100) / total);
  const fm = fe + mg;
  const ta = ti + al;
  const b =
    159.6 * (si + ti) - 173.3 * al + 72.1 * (fe + p) + 75.7 * mg - 39 * ca - 84.1 * na -
    2.43 * (si + ti) * fm - 0.91 * (si + ta + p) * nk + 17.6 * al * nk;
  const c = 2.75 * si + 15.7 * ta + 8.3 * fm + 10.2 * ca - 12.3 * nk + 0.3 * (al + fm + ca - p) * nk;
  // 아주 묽은 용융물에서 식이 거꾸로 가지 않게 한다.
  return -4.55 + b / Math.max(100, celsius + 273.15 - c);
}

/** 열팽창 계수(×10⁻⁶/K, 20–400℃). 몰 비율에 곱하는 Appen 계열 계수를 쓴다. */
export function expansion({ mole }: Analysis): number {
  const x = (key: Oxide) => mole[key] / 100;
  const s = x("SiO2");
  const boron = x("B2O3");
  const spare = x("Li2O") + x("Na2O") + x("K2O") + x("CaO") + x("BaO") - x("Al2O3");
  const known: Partial<Amounts> = {
    SiO2: s > 0.67 ? 3.8 - 10 * (s - 0.67) : 3.8,
    TiO2: 3 - 15 * (s - 0.5),
    B2O3: boron ? 1.25 * (4 - Math.min(4, spare / boron)) - 5 : 0,
    Al2O3: 4.2,
    Li2O: 27,
    Na2O: 39.5,
    K2O: 46.5,
    MgO: 3.4,
    CaO: 13,
    ZnO: 5,
    SrO: 16,
    BaO: 20,
    P2O5: 14,
  };
  // 계수를 모르는 미량 산화물은 산화철(FeO)과 같게 본다.
  return sum(OXIDES.map((key) => x(key) * (known[key] ?? (key === "Fe2O3" ? 11 : 5.5))));
}

/** 여러 배합을 비율대로 섞는다. 같은 원료는 한 줄로 합친다. */
export function blend(parts: { recipe: Recipe; share: number }[]): Recipe {
  const whole = sum(parts.map(({ share }) => share)) || 1;
  const merge = (pick: (recipe: Recipe) => Ingredient[], scale: (recipe: Recipe) => number) => {
    const rows: Ingredient[] = [];
    for (const { recipe, share } of parts) {
      for (const { material, amount } of pick(recipe)) {
        const add = (amount * scale(recipe) * share) / whole;
        const same = rows.find((row) => sameMaterial(row.material, material));
        if (same) same.amount += add;
        else rows.push({ material, amount: add });
      }
    }
    return rows.filter(({ amount }) => amount > 1e-9).map((row) => ({ ...row, amount: Math.round(row.amount * 100) / 100 }));
  };
  return {
    base: merge(({ base }) => base, ({ base }) => 100 / (totalOf(base) || 1)),
    additions: merge(({ additions }) => additions, () => 1),
  };
}

export const sameMaterial = (a: Ingredient["material"], b: Ingredient["material"]) =>
  a.name === b.name && OXIDES.every((key) => (a.oxides[key] ?? 0) === (b.oxides[key] ?? 0));

const sameRows = (a: Ingredient[], b: Ingredient[]) =>
  a.length === b.length && a.every((row, i) => row.amount === b[i].amount && sameMaterial(row.material, b[i].material));
export const sameRecipe = (a: Recipe, b: Recipe) => sameRows(a.base, b.base) && sameRows(a.additions, b.additions);
