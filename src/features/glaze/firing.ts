import type { Atmosphere, ConeRecord, Firing } from "../../bridge/model";

/** 오르톤 자립형 콘이 눕는 온도(℃), 마지막 100℃를 시간당 60℃로 올릴 때. Orton 온도 대응표. */
const CONES: [string, number][] = [
  ["07", 976], ["06", 998], ["05", 1031], ["04", 1063], ["03", 1086], ["02", 1102], ["01", 1119],
  ["1", 1137], ["2", 1142], ["3", 1152], ["4", 1162], ["5", 1186], ["6", 1222], ["7", 1239], ["8", 1249],
  ["9", 1260], ["10", 1285], ["11", 1294], ["12", 1306],
];

const RATE = 60;
/** 콘 표에서 속도가 네 배 느리면 약 37℃ 일찍 눕는 데서 구한, 열일이 e배가 되는 온도 폭. */
const FOLD = 26.7;

export const MIN_PEAK = 1000;
export const MAX_PEAK = 1300;

export const CONE_NAMES = CONES.map(([name]) => name);

/** 가마에 맞춘 값대로 구워졌을 때의 열. 오래 유지할수록 더 높은 온도로 구운 것과 같다. */
const plannedHeat = ({ peakC, holdMinutes }: Pick<Firing, "peakC" | "holdMinutes">) =>
  peakC + FOLD * Math.log(1 + ((holdMinutes / 60) * RATE) / FOLD);

/** 콘 기록에서 드러난 가마의 버릇. */
export interface Habit {
  /** 맞춘 값보다 더 받는 열(℃). 덜 받으면 음수다. */
  offsetC: number;
  /** 자리마다 다른 폭의 절반(±℃). 두 자리 넘게 적은 기록이 없으면 null. */
  spreadC: number | null;
  times: number;
}

const mean = (values: number[]) => values.reduce((total, value) => total + value, 0) / values.length;
const heatsOf = ({ top, middle, bottom }: ConeRecord) =>
  [top, middle, bottom].flatMap((name) => CONES.find(([cone]) => cone === name)?.[1] ?? []);

export function habitOf({ cones = [] }: Pick<Firing, "cones">): Habit | null {
  const seen = cones.map((record) => ({ record, heats: heatsOf(record) })).filter(({ heats }) => heats.length);
  if (!seen.length) return null;
  const spreads = seen.filter(({ heats }) => heats.length > 1).map(({ heats }) => (Math.max(...heats) - Math.min(...heats)) / 2);
  return {
    offsetC: mean(seen.map(({ record, heats }) => mean(heats) - plannedHeat(record))),
    spreadC: spreads.length ? mean(spreads) : null,
    times: seen.length,
  };
}

/** 유지 시간과 가마의 버릇까지 셈한 온도. */
export const heatwork = (firing: Firing) => plannedHeat(firing) + (habitOf(firing)?.offsetC ?? 0);

/** 최고 온도에 머문 셈이 되는 시간(초). */
export const soakSeconds = ({ holdMinutes }: Firing) => (FOLD / RATE) * 3600 + holdMinutes * 60;

/** 눕게 될 콘. */
export function coneOf(firing: Firing): string {
  const heat = heatwork(firing);
  return CONES.reduce((best, cone) => (Math.abs(cone[1] - heat) < Math.abs(best[1] - heat) ? cone : best))[0];
}

export const ATMOSPHERES: { value: Atmosphere; label: string }[] = [
  { value: "oxidation", label: "산화" },
  { value: "neutral", label: "중성" },
  { value: "lightReduction", label: "약한 환원" },
  { value: "reduction", label: "환원" },
  { value: "heavyReduction", label: "강한 환원" },
];
export const COOLINGS = [
  { value: "fast", label: "급랭" },
  { value: "normal", label: "보통" },
  { value: "slow", label: "서랭" },
] as const;

/** 유약 속 철과 동이 환원되는 정도. */
export const REDUCED: Record<Atmosphere, number> = {
  oxidation: 0.03,
  neutral: 0.3,
  lightReduction: 0.65,
  reduction: 0.88,
  heavyReduction: 0.96,
};

export const atmosphereName = (value: Atmosphere) => ATMOSPHERES.find((one) => one.value === value)!.label;
export const isReduced = (value: Atmosphere) => REDUCED[value] > 0.5;
export const firingText = (firing: Firing) => `${firing.peakC}℃ ${atmosphereName(firing.atmosphere)}`;
const common = (peakC: number, atmosphere: Atmosphere, holdMinutes: number): Firing => {
  const values = { name: "", peakC, atmosphere, holdMinutes, cooling: "normal" } as const;
  return { ...values, name: firingText(values) };
};
/** 흔한 소성. */
export const COMMON = [common(1250, "reduction", 30), common(1250, "oxidation", 30), common(1280, "reduction", 30), common(1220, "oxidation", 20)];

/** 견주어 볼 반대 분위기. */
export const otherAtmosphere = (firing: Firing): Firing => ({
  ...firing,
  atmosphere: isReduced(firing.atmosphere) ? "oxidation" : "reduction",
});

export const sameFiring = (a: Firing, b: Firing) =>
  a.peakC === b.peakC && a.atmosphere === b.atmosphere && a.holdMinutes === b.holdMinutes && a.cooling === b.cooling &&
  JSON.stringify(a.cones ?? []) === JSON.stringify(b.cones ?? []);
