import type { Generator, Motif, Pattern, Point, Texture } from "../../bridge/model";
import { thinnestOf } from "../coil/coil";
import { ringSize, sizeOf } from "../freeform/freeform";
import { bodyOf, foundation, spanX } from "../objects/presets";
import { planSize } from "../tray/tray";

export const MAX_TEXTURES = 4;
/** 도장 그림 한 변의 칸 수. */
const STAMP_PIXELS = 96;

export const MOTIF_NAMES: Record<Motif["type"], string> = {
  dot: "점",
  ring: "고리",
  square: "네모",
  flower: "꽃",
  leaf: "잎",
  image: "내 도장",
};
export const PATTERN_NAMES: Record<Pattern["type"], string> = { stamp: "도장", comb: "빗질", cloth: "천 자국", fingers: "손자국" };

export const textureName = ({ pattern }: Texture) =>
  pattern.type === "stamp" ? `도장 · ${MOTIF_NAMES[pattern.motif.type]}` : PATTERN_NAMES[pattern.type];

export type Where = "outside" | "inside" | "floor" | "top";
/** 문양을 넣을 수 있는 면. */
export interface Spot {
  value: Where;
  label: string;
}

const PLACES: Record<Where, Pick<Texture, "side" | "lay">> = {
  outside: { side: "outside", lay: "around" },
  inside: { side: "inside", lay: "around" },
  floor: { side: "inside", lay: "over" },
  top: { side: "outside", lay: "over" },
};
export const placeOf = (where: Where) => PLACES[where];
export const whereOf = ({ side, lay }: Texture) =>
  (Object.keys(PLACES) as Where[]).find((where) => PLACES[where].side === side && PLACES[where].lay === lay)!;

const HOLLOW: Spot[] = [
  { value: "outside", label: "겉" },
  { value: "inside", label: "안" },
  { value: "floor", label: "안 바닥" },
];

/** 고를 수 있는 면. 손잡이처럼 문양을 넣을 수 없는 형상이면 비어 있다. */
export function spotsOf(generator: Generator): Spot[] {
  const shape = foundation(generator);
  switch (shape.type) {
    case "wheel":
    case "bowl":
    case "coil":
    case "tray":
    case "freeform":
      return HOLLOW;
    case "box":
    case "cylinder":
      if (shape.wallMm !== null) return HOLLOW;
      return [{ value: "outside", label: "옆면" }, { value: "top", label: "윗면" }];
    case "extrusion":
      return [{ value: "top", label: "윗면" }, { value: "outside", label: "옆면" }];
    case "lid":
      if (shape.opening.type !== "round") return [];
      return [{ value: "top", label: "덮어" }, { value: "outside", label: "둘러" }];
    default:
      return [];
  }
}

/** 벽이나 판의 두께. 속이 찬 형상이면 null. */
export function thicknessOf(generator: Generator): number | null {
  const shape = foundation(generator);
  switch (shape.type) {
    case "wheel":
    case "bowl":
    case "tray":
    case "box":
    case "cylinder":
      return shape.wallMm;
    case "coil":
      return thinnestOf(shape);
    case "freeform":
      return Math.min(shape.wallMm, shape.rimMm ?? shape.wallMm);
    case "extrusion":
    case "lid":
      return shape.thicknessMm;
    default:
      return null;
  }
}

/** 위에서 본 가로세로. */
function footprint(generator: Generator): Point {
  const shape = foundation(generator);
  if (shape.type === "box") return [shape.widthMm, shape.depthMm];
  if (shape.type === "freeform") return [sizeOf(shape, 0), sizeOf(shape, 2)];
  const points = shape.type === "extrusion" ? shape.outline : shape.type === "tray" && shape.plan.type === "drawn" ? shape.plan.outline : null;
  if (points) {
    const size = (k: 0 | 1) => Math.max(...points.map((p) => p[k])) - Math.min(...points.map((p) => p[k]));
    return [size(0), size(1)];
  }
  if (shape.type === "tray" && shape.plan.type !== "drawn") return planSize(shape.plan);
  const [from, to] = spanX(shape);
  if (shape.type === "coil" && shape.plan) {
    const [width, depth] = planSize(shape.plan);
    return [to - from, to - from + depth - width];
  }
  return [to - from, to - from];
}

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** 그 면에 어울리는 여백과 도장의 크기, 개수. */
function fitted(generator: Generator, where: Where) {
  const shape = foundation(generator);
  const [width, depth] = footprint(generator);
  if (where === "floor" || where === "top") {
    // 바닥은 입구보다 좁다.
    const base = where === "floor" ? floorRadius(generator) : null;
    const [w, d] = base === null ? [width, depth] : [base * 2, (base * 2 * depth) / width];
    const highMm = 4;
    const sizeMm = Math.round(clamp(Math.min(w, d) * 0.22, 6, 24));
    const count = (span: number) => Math.max(1, Math.floor((span - 2 * highMm) / (sizeMm * 1.35)));
    return { lowMm: 0, highMm, sizeMm, columns: count(w), rows: count(d) };
  }
  const height = bodyOf(generator)?.height ?? (shape.type === "extrusion" || shape.type === "lid" ? shape.thicknessMm : 60);
  const edge = height < 25 ? 0 : Math.round(clamp(height * 0.12, 3, 12));
  const slab = shape.type === "freeform" || (shape.type === "coil" && shape.plan !== null);
  const round = !slab && !["box", "tray", "extrusion"].includes(shape.type);
  const around = round ? Math.PI * width : slab ? (Math.PI * (width + depth)) / 2 : 2 * (width + depth);
  const sizeMm = Math.round(clamp(height * 0.18, 4, 22));
  return {
    // 둥근 기물의 안쪽은 바닥 가운데에서부터 잰다.
    lowMm: shape.type === "lid" ? 0 : where === "inside" ? (round ? Math.round(floorRadius(generator)) + edge : Math.max(edge, 8)) : edge,
    highMm: edge,
    sizeMm,
    columns: Math.max(1, Math.round(around / (sizeMm * 1.4))),
    rows: clamp(Math.floor((height - 2 * edge) / (sizeMm * 1.6)), 1, 3),
  };
}

/** 안쪽 바닥의 대략의 반지름. */
function floorRadius(generator: Generator): number {
  const shape = foundation(generator);
  const wall = thicknessOf(generator) ?? 0;
  switch (shape.type) {
    case "wheel":
      return shape.outer[0][0] * 0.9;
    case "coil":
      return Math.max(5, shape.path[0][0] - wall / 2);
    case "bowl":
      return Math.max(shape.footMm / 2, shape.diameterMm * 0.2);
    case "freeform":
      return Math.max(5, ringSize(shape, 0, 0) / 2 - wall / 2);
    case "cylinder":
      return shape.diameterMm / 2 - wall;
    case "tray": {
      const lean = Math.tan((shape.leanDeg * Math.PI) / 180) * shape.heightMm;
      return Math.max(5, footprint(generator)[0] / 2 - wall - lean);
    }
    default:
      return footprint(generator)[0] / 2 - wall;
  }
}

/** 물레 기물의 겉에서, 굽부터 벽이 서기 시작하는 곳까지의 길이. 그 아래에 찍은 도장은 바닥 쪽으로 말려 들어간다. */
function belly(generator: Generator): number {
  const shape = foundation(generator);
  if (shape.type !== "wheel") return 0;
  let [far, total] = [0, 0];
  let standing = false;
  shape.outer.slice(1).forEach(([x, y], i) => {
    const [dx, dy] = [x - shape.outer[i][0], y - shape.outer[i][1]];
    const step = Math.hypot(dx, dy);
    standing ||= dy > 0.9 * step;
    if (!standing) far += step;
    total += step;
  });
  // 끝까지 서지 않는 접시나 그릇은 아래 삼분의 일만 비운다.
  return Math.round(Math.min(far, total / 3));
}

const PATTERNS: { [K in Pattern["type"]]: { pattern: Extract<Pattern, { type: K }>; depthMm: number } } = {
  stamp: {
    pattern: { type: "stamp", motif: { type: "flower" }, sizeMm: 14, columns: 8, rows: 1, stagger: true, turnDeg: 0, raised: false },
    depthMm: 1,
  },
  comb: { pattern: { type: "comb", angleDeg: 0, spacingMm: 4, waveMm: 0, wavelengthMm: 40, loose: 0.2 }, depthMm: 0.8 },
  cloth: { pattern: { type: "cloth", angleDeg: 0, spacingMm: 2.5, loose: 0.4 }, depthMm: 0.5 },
  // 손끝 하나의 너비쯤으로, 눌린 자리가 눈에 띄되 벽이 얇아 보이지 않는 깊이
  fingers: { pattern: { type: "fingers", sizeMm: 17, loose: 0.5, seed: 1 }, depthMm: 0.9 },
};

function margins(type: Pattern["type"], generator: Generator, where: Where, { lowMm, highMm }: Pick<Texture, "lowMm" | "highMm">) {
  return { lowMm: type === "stamp" && where === "outside" ? Math.max(lowMm, belly(generator)) : lowMm, highMm };
}

/** 그 기물에 맞춰 시작하는 문양. */
export function startTexture(type: Pattern["type"], generator: Generator, where = spotsOf(generator)[0].value): Texture {
  const { sizeMm, columns, rows, ...edges } = fitted(generator, where);
  const { pattern, depthMm } = PATTERNS[type];
  return {
    pattern: pattern.type === "stamp" ? { ...pattern, sizeMm, columns, rows } : pattern,
    depthMm,
    ...PLACES[where],
    ...margins(type, generator, where, edges),
  };
}

/** 다른 면으로 옮긴다. 여백과 도장 개수는 새 면에 맞춘다. */
export function moveTexture(texture: Texture, generator: Generator, where: Where): Texture {
  const { sizeMm, columns, rows, ...edges } = fitted(generator, where);
  const { pattern } = texture;
  return {
    ...texture,
    pattern: pattern.type === "stamp" ? { ...pattern, sizeMm, columns, rows } : pattern,
    ...PLACES[where],
    ...margins(pattern.type, generator, where, edges),
  };
}

/** 그림을 도장으로 바꾼다. 어두운 곳이 눌리고, 어두운 바탕의 그림은 뒤집어 읽는다. */
export async function readStamp(file: File): Promise<Motif> {
  const source = URL.createObjectURL(file);
  try {
    const image = new Image();
    image.src = source;
    await image.decode();
    const n = STAMP_PIXELS;
    const canvas = new OffscreenCanvas(n, n);
    const context = canvas.getContext("2d", { willReadFrequently: true })!;
    context.fillStyle = "#fff";
    context.fillRect(0, 0, n, n);
    context.imageSmoothingQuality = "high";
    const scale = n / Math.max(image.naturalWidth, image.naturalHeight);
    const [w, h] = [image.naturalWidth * scale, image.naturalHeight * scale];
    const [left, top] = [(n - w) / 2, (n - h) / 2];
    context.drawImage(image, left, top, w, h);
    return { type: "image", pixels: pressureOf(context.getImageData(0, 0, n, n).data, n, [left, top, w, h]) };
  } catch (reason) {
    if (reason instanceof RangeError) throw new Error("그림에 밝고 어두운 차이가 없습니다. 흰 바탕에 검은 무늬가 있는 그림을 넣어 주세요");
    throw new Error("그림을 읽지 못했습니다. PNG나 JPEG 같은 이미지 파일을 넣어 주세요");
  } finally {
    URL.revokeObjectURL(source);
  }
}

/** 칸마다 눌리는 정도(두 자리 16진수). `[left, top, w, h]`는 그림이 놓인 자리다. */
export function pressureOf(rgba: Uint8ClampedArray, n: number, [left, top, w, h]: [number, number, number, number]): string {
  const dark = Array.from({ length: n * n }, (_, i) => 255 - (0.299 * rgba[4 * i] + 0.587 * rgba[4 * i + 1] + 0.114 * rgba[4 * i + 2]));
  const [x0, y0, x1, y1] = [Math.ceil(left), Math.ceil(top), Math.floor(left + w) - 1, Math.floor(top + h) - 1];
  const within = (i: number) => i % n >= x0 && i % n <= x1 && Math.floor(i / n) >= y0 && Math.floor(i / n) <= y1;
  const inside = dark.filter((_, i) => within(i));
  const [low, high] = [Math.min(...inside), Math.max(...inside)];
  if (!(high - low > 20)) throw new RangeError();
  const level = (value: number) => (value - low) / (high - low);
  const rim = dark.filter((_, i) => within(i) && (i % n === x0 || i % n === x1 || Math.floor(i / n) === y0 || Math.floor(i / n) === y1));
  const flipped = rim.reduce((sum, value) => sum + level(value), 0) / rim.length > 0.5;
  return dark
    .map((value, i) => {
      if (!within(i)) return "00";
      const v = level(value);
      return Math.round(255 * (flipped ? 1 - v : v)).toString(16).padStart(2, "0");
    })
    .join("");
}
