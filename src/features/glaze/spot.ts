import { hexOf, linear, type Rgb } from "./fired";

/** 사진에서 누른 동그란 자리. 사진의 픽셀 좌표다. */
export interface Spot {
  x: number;
  y: number;
  radius: number;
}

/** 밝기를 아는 기준. 종이는 흔한 복사지의 반사율이다. */
export const REFERENCES = [
  { value: "paper", label: "흰 종이", reflectance: 0.88 },
  { value: "gray", label: "회색 카드", reflectance: 0.18 },
] as const;
export type Reference = (typeof REFERENCES)[number]["value"];

export interface Reading {
  /** 사진에 찍힌 그대로의 빛(선형). */
  light: Rgb;
  /** 번쩍이거나 튀어 셈에서 뺀 비율. */
  dropped: number;
  /** 사진의 가장 밝은 값에 걸린 비율. */
  clipped: number;
}

const LINEAR = Array.from({ length: 256 }, (_, v) => linear(`#${v.toString(16).padStart(2, "0").repeat(3)}`)[0]);
const middle = (values: number[]) => values.sort((a, b) => a - b)[values.length >> 1];

/** 자리의 고른 색을 읽는다. 유약에 비친 빛과 점은 가운데 밝기에서 멀어 빠진다. */
export function readSpot({ data, width, height }: Pick<ImageData, "data" | "width" | "height">, { x, y, radius }: Spot): Reading | null {
  const found: { light: Rgb; tone: number }[] = [];
  let clipped = 0;
  for (let row = Math.max(0, Math.ceil(y - radius)); row <= Math.min(height - 1, y + radius); row++) {
    for (let column = Math.max(0, Math.ceil(x - radius)); column <= Math.min(width - 1, x + radius); column++) {
      if (Math.hypot(column - x, row - y) > radius) continue;
      const at = (row * width + column) * 4;
      if (data[at + 3] < 128) continue;
      const light: Rgb = [LINEAR[data[at]], LINEAR[data[at + 1]], LINEAR[data[at + 2]]];
      if (Math.max(data[at], data[at + 1], data[at + 2]) >= 253) clipped++;
      found.push({ light, tone: Math.sqrt(0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]) });
    }
  }
  if (!found.length) return null;
  const center = middle(found.map(({ tone }) => tone));
  const spread = middle(found.map(({ tone }) => Math.abs(tone - center)));
  const kept = found.filter(({ tone }) => Math.abs(tone - center) <= Math.max(0.03, 3 * spread));
  const mean = (i: number) => kept.reduce((sum, { light }) => sum + light[i], 0) / kept.length;
  return { light: [mean(0), mean(1), mean(2)], dropped: 1 - kept.length / found.length, clipped: clipped / found.length };
}

/** 기준 자리에 견주어 조명의 색과 밝기를 걷어 낸 색. */
export function trueColor(seen: Reading, reference: Reading, kind: Reference): string {
  const { reflectance } = REFERENCES.find(({ value }) => value === kind)!;
  const [r, g, b] = seen.light.map((v, i) => (v / Math.max(reference.light[i], 1e-4)) * reflectance);
  return hexOf([r, g, b]);
}

/** 기준으로 쓰기 어려운 까닭. */
export function referenceProblem({ light, clipped }: Reading): string | null {
  if (clipped > 0.05) return "기준이 하얗게 날아가 색이 어긋날 수 있습니다. 조금 어둡게 찍은 사진이 좋습니다";
  if (Math.max(...light) < 0.03) return "기준이 너무 어둡습니다. 흰 종이나 회색 카드를 눌렀는지 확인하세요";
  return null;
}

/** 시편 자리의 색을 믿기 어려운 까닭. */
export function spotProblem({ dropped, clipped }: Reading): string | null {
  return dropped > 0.3 || clipped > 0.3 ? "번쩍이거나 색이 고르지 않은 자리입니다. 옆을 눌러 보세요" : null;
}
