import type { Layer, MixedGlaze } from "../../bridge/model";
import { colorOn, fire, flowOf, hexOf, linear, rawThickness, type Fired, type Nudge, type Rgb } from "./fired";
import type { Kiln } from "./glazes";
import { heatSpread } from "./similar";

/** 한 가지가 흔들릴 때 나올 수 있는 양쪽 색. */
export interface Swing {
  cause: string;
  low: { label: string; color: string };
  high: { label: string; color: string };
  /** 가운데 색에서 벗어나는 정도(CIELAB 거리). */
  gap: number;
  /** 양쪽에서 흘러내리는 길이. */
  flowMm: [number, number];
}

export type Size = "작음" | "보통" | "큼";
const sizeOf = (gap: number): Size => (gap < 3 ? "작음" : gap < 7 ? "보통" : "큼");

export interface Outlook {
  color: string;
  /** 같은 유약이라도 구울 때마다 달라지게 하는 것. 크게 흔드는 것부터. */
  swings: Swing[];
  /** 모두 겹쳤을 때 벗어나는 정도. */
  gap: number;
  size: Size;
  /** 앱의 짐작이 틀릴 수 있는 정도. */
  doubt: Swing & { size: Size };
  /** 어두운 색에서 밝은 색으로. */
  band: string[];
}

/** 선형 RGB를 CIELAB(D65)으로. */
export function lab([r, g, b]: Rgb): Rgb {
  const f = (t: number) => (t > 216 / 24389 ? Math.cbrt(t) : (t * 24389) / 27 / 116 + 16 / 116);
  const x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
  const y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
  const z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}
const apart = (a: Rgb, b: Rgb) => {
  const [p, q] = [lab(a), lab(b)];
  return Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
};

/** 환원 정도가 한 번의 소성에서 흔들리는 폭. 다섯 단계 사이의 절반쯤이다. */
const DRAFT = 0.12;
/** 환원으로 붉어진 동은 식는 동안 다시 산화되기도 해서 훨씬 크게 흔들린다. */
const FICKLE_DRAFT = 0.3;

/** 두께, 가마 안의 자리, 분위기, 추정 오차를 하나씩 흔들어 색이 어디까지 갈 수 있는지 본다. */
export function outlook(glaze: MixedGlaze, { firing, clay }: Kiln, layer: Layer): Outlook {
  const raw = rawThickness(layer);
  const ground = clay.firedColor;
  const middle = fire(glaze, firing, clay);
  const center = colorOn(middle, ground, raw);
  // 담가 입히면 자리마다 두께가 더 고르지 않다.
  const uneven = layer.type === "dip" ? 0.2 : 0.1;
  const [thin, thick] = [raw * (1 - uneven), raw * (1 + uneven)];
  const spread = heatSpread(firing);
  const off = middle.report.doubt(raw);
  const swing = (cause: string, [low, high]: [[string, Fired, number], [string, Fired, number]]): Swing => {
    const [a, b] = [low, high].map(([, fired, mm]) => colorOn(fired, ground, mm));
    return {
      cause,
      low: { label: low[0], color: hexOf(a) },
      high: { label: high[0], color: hexOf(b) },
      gap: Math.max(apart(center, a), apart(center, b)),
      flowMm: [flowOf(low[1], low[2]), flowOf(high[1], high[2])],
    };
  };
  const draft = middle.report.fickle ? FICKLE_DRAFT : DRAFT;
  const nudged = (nudge: Nudge) => fire(glaze, firing, clay, nudge);
  const guess = (sign: number): Fired => ({
    ...middle,
    absorb: middle.absorb.map((v) => v * Math.exp(sign * off)) as Rgb,
    scatter: middle.scatter.map((v) => v * Math.exp(-sign * off)) as Rgb,
  });
  const swings = [
    swing("두께", [[`${thin.toFixed(2)} mm`, middle, thin], [`${thick.toFixed(2)} mm`, middle, thick]]),
    swing("가마 안 온도", [
      [`${Math.round(spread)}℃ 낮게`, nudged({ heatC: -spread }), raw],
      [`${Math.round(spread)}℃ 높게`, nudged({ heatC: spread }), raw],
    ]),
    swing("분위기", [["산화 쪽", nudged({ reduced: -draft }), raw], ["환원 쪽", nudged({ reduced: draft }), raw]]),
  ].sort((a, b) => b.gap - a.gap);
  const doubt = swing("추정 오차", [["옅게", guess(-1), raw], ["짙게", guess(1), raw]]);
  const gap = Math.hypot(...swings.map((one) => one.gap));
  const color = hexOf(center);
  const band = [color, ...[...swings, doubt].flatMap(({ low, high }) => [low.color, high.color])].sort(
    (a, b) => lab(linear(a))[0] - lab(linear(b))[0],
  );
  return { color, swings, gap, size: sizeOf(gap), doubt: { ...doubt, size: sizeOf(doubt.gap) }, band };
}
