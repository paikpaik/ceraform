import type { Freeform, PointEdge, Vec3 } from "../../bridge/model";

// 겉면과 입술은 crates/ceramic-geometry/src/freeform.rs와 같은 식으로 계산한다.

export type Rings = Vec3[][];

/** 겉면을 정하는 값. 두께는 뺀다. */
export type Frame = Pick<Freeform, "rings" | "edges">;

/** 한 번에 옮기거나 날을 세우는 묶음. */
export type Span = "point" | "ring" | "rib";

/** 고른 고리와 그 고리에서 고른 점. */
export interface Grip {
  ring: number;
  point: number | null;
}

export type Axis = 0 | 1 | 2;

const STEP_MM = 3;
const STEPS = [5, 24] as const;
const LIP_STEPS = 10;
const LIP_SMOOTHING = 24;
const MITER = 2;

const add = (a: Vec3, b: Vec3, k: number): Vec3 => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const sub = (a: Vec3, b: Vec3) => add(a, b, -1);
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const length = (v: Vec3) => Math.sqrt(dot(v, v));
const unit = (v: Vec3) => add([0, 0, 0], v, 1 / Math.max(length(v), 1e-9));
const mean = (values: number[]) => values.reduce((sum, v) => sum + v, 0) / values.length;

/** 매듭마다 앞 구간의 끝과 뒤 구간의 처음에서 잰 기울기. 날이 선 매듭에서만 서로 다르다. */
type Slopes = [Vec3[], Vec3[]];
/** 몇 번째 구간에서 얼마나(0~1) 간 곳. */
type Spot = [number, number];

/** 매듭에서의 값을 지나는 삼차 스플라인. 날이 없는 매듭에서는 두 번째 미분까지 이어진다. */
class Spline {
  private known = new Map<string, [number[][], number[][]]>();

  constructor(
    private gaps: number[],
    private closed: boolean,
  ) {}

  /** 매듭의 값을 기울기로 옮기는 행렬. 날은 매듭에 단 경첩이고, 0에 가까울수록 뻣뻣하다. */
  private weights(sharp: number[]): [number[][], number[][]] {
    const key = sharp.join();
    const known = this.known.get(key);
    if (known) return known;
    const { gaps, closed } = this;
    const n = sharp.length;
    let size = n;
    const bends = sharp.map((s, i) => (s > 0 && (closed || (i > 0 && i < n - 1)) ? size++ : null));
    // 오른쪽 n칸은 값의 계수다.
    const rows = Array.from({ length: size }, () => new Array<number>(size + n).fill(0));
    const parts = (i: number, side: number): [number, number][] => (bends[i] === null ? [[i, 1]] : [[i, 1], [bends[i]!, side]]);
    gaps.forEach((gap, a) => {
      const b = (a + 1) % n;
      for (const [own, other] of [[parts(a, 0.5), parts(b, -0.5)], [parts(b, -0.5), parts(a, 0.5)]]) {
        for (const [row, weight] of own) {
          for (const [col, k] of own) rows[row][col] += (weight * k * 2) / gap;
          for (const [col, k] of other) rows[row][col] += (weight * k) / gap;
          rows[row][size + b] += (weight * 3) / (gap * gap);
          rows[row][size + a] -= (weight * 3) / (gap * gap);
        }
      }
      for (const i of [a, b]) if (bends[i] !== null) rows[bends[i]!][bends[i]!] += (1 - sharp[i]) / sharp[i] / gap;
    });
    for (let i = 0; i < size; i++) {
      const pivot = rows[i][i];
      rows[i] = rows[i].map((v) => v / pivot);
      rows.forEach((row, k) => {
        const by = row[i];
        if (k !== i && by !== 0) rows[k] = row.map((v, c) => v - by * rows[i][c]);
      });
    }
    const side = (by: number) =>
      sharp.map((_, i) => {
        const [middle, bend] = [rows[i].slice(size), bends[i]];
        return bend === null ? middle : middle.map((v, c) => v + by * rows[bend][size + c]);
      });
    const made: [number[][], number[][]] = [side(-0.5), side(0.5)];
    this.known.set(key, made);
    return made;
  }

  slopes(values: Vec3[], sharp: number[]): Slopes {
    const [before, after] = this.weights(sharp).map((rows) =>
      rows.map((row) => row.reduce<Vec3>((sum, k, i) => add(sum, values[i], k), [0, 0, 0])),
    );
    return [before, after];
  }

  /** 값과 기울기. t가 0이면 그 구간의 처음을, 1이면 끝을 읽는다. */
  at(values: Vec3[], [before, after]: Slopes, [i, t]: Spot): [Vec3, Vec3] {
    const h = this.gaps[i];
    const j = (i + 1) % values.length;
    const mix = (a: number, ma: number, b: number, mb: number) =>
      add(add(add(add([0, 0, 0], values[i], a), after[i], ma), values[j], b), before[j], mb);
    const [t2, t3] = [t * t, t * t * t];
    return [
      mix(2 * t3 - 3 * t2 + 1, (t3 - 2 * t2 + t) * h, 3 * t2 - 2 * t3, (t3 - t2) * h),
      mix((6 * t2 - 6 * t) / h, 3 * t2 - 4 * t + 1, (6 * t - 6 * t2) / h, 3 * t2 - 2 * t),
    ];
  }
}

/** 매듭에서 정한 날을 사이에서 읽는다. 옆 매듭으로 가며 부드럽게 바뀐다. */
function fading(sharp: number[], [i, t]: Spot): number {
  const [a, b] = [sharp[i], sharp[(i + 1) % sharp.length]];
  const now = a + (b - a) * t * t * (3 - 2 * t);
  return now < 1e-6 ? 0 : now;
}

type Way = "level" | "upright";
const NO_EDGES: PointEdge[] = [];

/** 고리마다 점마다의 날. */
function sharpness({ rings, edges = NO_EDGES }: Frame, way: Way): number[][] {
  const made = rings.map((ring) => ring.map(() => 0));
  for (const edge of edges) made[edge.ring][edge.point] = edge[way];
  return made;
}

/** 두 방향의 곡선. 간격의 제곱근으로 매듭을 놓는다. */
function netOf({ rings }: Frame) {
  const count = rings[0].length;
  const near = (a: Vec3, b: Vec3) => Math.sqrt(length(sub(b, a)));
  const aroundGaps = rings[0].map((_, j) => mean(rings.map((ring) => near(ring[j], ring[(j + 1) % count]))));
  const upGaps = rings.slice(1).map((ring, i) => mean(ring.map((p, j) => near(rings[i][j], p))));
  return { aroundGaps, upGaps, across: new Spline(aroundGaps, true), up: new Spline(upGaps, false) };
}

interface Skin {
  /** 아래에서 위로 한 줄씩 나눈 겉면의 점. */
  grid: Vec3[][];
  /** 입구 둘레의 점과 입술이 솟는 방향, 바깥 방향. 날 위에서는 바깥 방향이 두 벽의 안쪽 면이 만나는 데까지 길어진다. */
  brim: { at: Vec3; up: Vec3; out: Vec3 }[];
  /** 고리를 지나는 닫힌 곡선. */
  around: Vec3[][];
  /** 같은 번호의 점을 아래에서 위로 잇는 곡선. */
  upward: Vec3[][];
  /** 고리마다 곡선의 자리마다의 가로 날. */
  levels: number[][];
  /** 세로줄마다 곡선의 자리마다의 세로 날. */
  uprights: number[][];
}

const skins = new WeakMap<Rings, { edges: Frame["edges"]; skin: Skin }>();

export function skinOf(frame: Frame): Skin {
  const { rings, edges } = frame;
  const known = skins.get(rings);
  if (known && known.edges === edges) return known.skin;
  const { aroundGaps, upGaps, across, up } = netOf(frame);
  const [levels, uprights] = [sharpness(frame, "level"), sharpness(frame, "upright")];
  const spots = (gaps: number[]) =>
    gaps.flatMap((gap, i) => {
      const steps = Math.min(STEPS[1], Math.max(STEPS[0], Math.ceil((gap * gap) / STEP_MM)));
      return Array.from({ length: steps }, (_, s): Spot => [i, s / steps]);
    });
  const slopes = rings.map((ring, i) => across.slopes(ring, uprights[i]));
  const heights: Spot[] = [...spots(upGaps), [upGaps.length - 1, 1]];
  const top = heights[heights.length - 1];
  const count = rings[0].length;
  const places = spots(aroundGaps);
  const columns = places.map((u) => {
    const read = (spot: Spot) => rings.map((ring, i) => across.at(ring, slopes[i], spot));
    const pairs = read(u);
    const points = pairs.map(([p]) => p);
    const sharp = levels.map((ring) => fading(ring, u));
    const rises = up.slopes(points, sharp);
    const [at, rise] = up.at(points, rises, top);
    // 세로로 날이 선 줄에서는 날의 양쪽 벽을 함께 본다.
    const edged = u[1] === 0 && uprights.some((ring) => ring[u[0]] > 0);
    const faces = [pairs, ...(edged ? [read([(u[0] + count - 1) % count, 1])] : [])].map((side) => {
      const sides = side.map(([, slope]) => slope);
      return unit(cross(up.at(sides, up.slopes(sides, sharp), top)[0], rise));
    });
    const out = unit(faces.reduce((sum, face) => add(sum, face, 1)));
    const reach = 1 / Math.max(1 / MITER, Math.min(...faces.map((face) => dot(out, face))));
    return { points, line: heights.map((v) => up.at(points, rises, v)[0]), brim: { at, up: unit(rise), out, reach } };
  });
  let rises = columns.map(({ brim }) => brim.up);
  for (let i = 0; i < LIP_SMOOTHING; i++) {
    const n = rises.length;
    rises = rises.map((up, j) => add(add(add([0, 0, 0], up, 0.5), rises[(j + 1) % n], 0.25), rises[(j + n - 1) % n], 0.25));
  }
  const skin = {
    grid: heights.map((_, i) => columns.map(({ line }) => line[i])),
    brim: columns.map(({ brim: { at, out, reach } }, j) => ({
      at,
      out: add([0, 0, 0], out, reach),
      up: unit(add(rises[j], out, -dot(rises[j], out))),
    })),
    around: rings.map((_, i) => columns.map(({ points }) => points[i])),
    upward: rings[0].map((_, j) => {
      const line = rings.map((ring) => ring[j]);
      const rises = up.slopes(line, levels.map((ring) => ring[j]));
      return heights.map((v) => up.at(line, rises, v)[0]);
    }),
    levels: levels.map((ring) => places.map((u) => fading(ring, u))),
    uprights: rings[0].map((_, j) => heights.map(([i, s]) => uprights[i][j] * (1 - s) + uprights[i + 1][j] * s)),
  };
  skins.set(rings, { edges, skin });
  return skin;
}

const boundsOf = (points: Vec3[], axis: Axis): [number, number] => {
  let [low, high] = [Infinity, -Infinity];
  for (const p of points) [low, high] = [Math.min(low, p[axis]), Math.max(high, p[axis])];
  return [low, high];
};

/** 반원 입술까지 넣은 기물의 범위. */
export function extentOf({ wallMm, rimMm, ...frame }: Freeform, axis: Axis): [number, number] {
  const { grid, brim } = skinOf(frame);
  const half = (rimMm ?? wallMm) / 2;
  const lip = brim.flatMap(({ at, up, out }) =>
    Array.from({ length: LIP_STEPS }, (_, s) => {
      const angle = (Math.PI * (s + 1)) / LIP_STEPS;
      return add(add(at, out, half * (Math.cos(angle) - 1)), up, half * Math.sin(angle));
    }),
  );
  return boundsOf([...grid.flat(), ...lip], axis);
}

const spanOf = ([low, high]: [number, number]) => high - low;

/** 바깥에서 잰 너비, 높이, 깊이. */
export const sizeOf = (shape: Freeform, axis: Axis) => spanOf(extentOf(shape, axis));

/** 겉면을 나누는 칸 수가 바뀌며 잰 크기가 튀는 폭. */
const FACET_MM = 0.03;

/** 정해 둔 크기. 칸 수 때문에 튄 만큼은 0.1mm 단위의 값으로 되돌려 고칠 때마다 쌓이지 않게 한다. */
export function setSize(shape: Freeform, axis: Axis): number {
  const size = sizeOf(shape, axis);
  const round = Math.round(size * 10) / 10;
  return Math.abs(size - round) <= FACET_MM ? round : size;
}

/** 고리를 지나는 곡선의 너비나 깊이. */
export const ringSize = (frame: Frame, ring: number, axis: 0 | 2) => spanOf(boundsOf(skinOf(frame).around[ring], axis));

export const ringHeight = (rings: Rings, ring: number) => mean(rings[ring].map((p) => p[1]));

const tidy = (value: number) => Math.round(value * 1000) / 1000 || 0;
const withAxis = (point: Vec3, axis: Axis, value: number) => point.map((v, i) => (i === axis ? tidy(value) : v)) as Vec3;

/** 이만큼 가까우면 맞은 것으로 본다. */
const CLOSE_MM = 0.002;

/**
 * 잰 값이 목표가 되는 배율로 만든 것. 곡선과 입술이 배율을 그대로 따르지는 않아 몇 번 고쳐 잡는다.
 * 겉면을 나누는 칸 수가 바뀌는 곳에서는 잰 값이 튀므로 목표를 양쪽에서 좁히고 가장 가까운 것을 고른다.
 */
function reach<T>(target: number, make: (scale: number) => T, measure: (made: T) => number): T {
  let scale = 1;
  let [low, high] = [0, Infinity];
  let best = { made: make(scale), off: Infinity };
  for (let i = 0; i < 12; i++) {
    const made = i ? make(scale) : best.made;
    const size = measure(made);
    const off = Math.abs(size - target);
    if (off < best.off) best = { made, off };
    if (off < CLOSE_MM || high - low < 1e-7) break;
    if (size < target) low = Math.max(low, scale);
    else high = Math.min(high, scale);
    const next = (scale * target) / size;
    scale = next > low && next < high ? next : (low + high) / 2;
    if (!Number.isFinite(scale)) break;
  }
  return best.made;
}

/** 한 방향만 늘인다. 높이는 바닥에서, 나머지는 가운데에서 늘어난다. */
function stretched(shape: Freeform, axis: Axis, target: number): Freeform {
  const center = axis === 1 ? 0 : mean(extentOf(shape, axis));
  const make = (scale: number): Freeform => ({
    ...shape,
    rings: shape.rings.map((ring) => ring.map((p) => withAxis(p, axis, center + (p[axis] - center) * scale))),
  });
  return reach(target, make, (made) => sizeOf(made, axis));
}

const AXES: Axis[] = [0, 1, 2];

/** 바깥 크기를 맞춘다. 한 방향을 늘이면 곡선이 고르게 다시 놓여 다른 방향도 조금 달라지므로 번갈아 맞춘다. */
function fitted(shape: Freeform, sizes: number[]): Freeform {
  const offOf = (made: Freeform) => AXES.map((axis) => Math.abs(sizeOf(made, axis) - sizes[axis]));
  let [made, off] = [shape, offOf(shape)];
  let best = { made, worst: Math.max(...off) };
  for (let i = 0; i < 6 && best.worst >= CLOSE_MM; i++) {
    for (const axis of AXES) if (off[axis] >= CLOSE_MM) made = stretched(made, axis, sizes[axis]);
    off = offOf(made);
    if (Math.max(...off) < best.worst) best = { made, worst: Math.max(...off) };
  }
  return best.made;
}

/** 한 방향의 바깥 크기를 바꾼다. 다른 방향의 크기는 지킨다. */
export const resized = (shape: Freeform, axis: Axis, target: number) =>
  fitted(shape, AXES.map((k) => (k === axis ? target : setSize(shape, k))));

/** 바깥 크기를 지키며 벽 두께를 바꾼다. 입술 높이가 두께를 따라 달라지는 만큼 점을 옮긴다. */
export const thickened = (shape: Freeform, walls: Partial<Pick<Freeform, "wallMm" | "rimMm">>) =>
  fitted({ ...shape, ...walls }, AXES.map((axis) => setSize(shape, axis)));

export function ringResized(frame: Frame, ring: number, axis: 0 | 2, target: number): Rings {
  const center = mean(boundsOf(skinOf(frame).around[ring], axis));
  return reach(
    target,
    (scale) =>
      frame.rings.map((points, i) => (i === ring ? points.map((p) => withAxis(p, axis, center + (p[axis] - center) * scale)) : points)),
    (rings) => ringSize({ ...frame, rings }, ring, axis),
  );
}

/** 위아래 점 사이가 이 비율보다 좁아지면 이웃한 점도 밀린다. */
const SQUEEZE = 0.5;

/** 한 점의 높이를 바꾼다. 위아래 점은 흙이 눌리듯 밀려 차례가 뒤집히지 않는다. */
function pressed(levels: number[], ring: number, height: number): number[] {
  const next = levels.with(ring, height);
  // 바닥까지 눌려도 남은 높이를 고르게 나눈다.
  const share = height < levels[ring] ? Math.max(0, Math.min(SQUEEZE, height / levels[ring])) : SQUEEZE;
  for (let i = ring - 1; i > 0 && levels[i] < levels[i + 1]; i--) {
    next[i] = Math.min(levels[i], next[i + 1] - (levels[i + 1] - levels[i]) * share);
  }
  for (let i = ring + 1; i < levels.length && levels[i] > levels[i - 1]; i++) {
    next[i] = Math.max(levels[i], next[i - 1] + (levels[i] - levels[i - 1]) * share);
  }
  return next;
}

const lifted = (rings: Rings, ring: number, by: number, held: (point: number) => boolean): Rings => {
  if (by === 0) return rings;
  const columns = rings[0].map((_, j) => {
    const levels = rings.map((points) => points[j][1]);
    return held(j) ? pressed(levels, ring, levels[ring] + by) : levels;
  });
  return rings.map((points, i) => points.map((p, j) => (columns[j][i] === p[1] ? p : withAxis(p, 1, columns[j][i]))));
};

export const ringLifted = (rings: Rings, ring: number, height: number): Rings =>
  lifted(rings, ring, height - ringHeight(rings, ring), () => true);

/** 점을 옮긴다. 고리나 세로줄이면 거기에 든 점이 함께 간다. 맨 아래 고리는 바닥을 떠나지 않고, 세로줄은 옆으로만 간다. */
export function moved(rings: Rings, { ring, point }: Grip, to: Vec3, span: Span): Rings {
  if (point === null) return rings;
  const by = sub(to, rings[ring][point]);
  const held = (j: number) => span === "ring" || j === point;
  const beside: Vec3 = [by[0], 0, by[2]];
  return lifted(rings, ring, ring === 0 || span === "rib" ? 0 : by[1], held).map((points, i) =>
    i === ring || span === "rib" ? points.map((p, j) => (held(j) ? (add(p, beside, 1).map(tidy) as Vec3) : p)) : points,
  );
}

const spotsIn = ({ rings }: Frame, { ring, point }: Grip, span: Span): [number, number][] =>
  span === "ring"
    ? rings[ring].map((_, j) => [ring, j])
    : point === null
      ? []
      : span === "rib"
        ? rings.map((_, i) => [i, point])
        : [[ring, point]];

/** 고른 자리에 세운 날. 자리마다 다르면 가장 큰 값이다. */
export function edgeAt(frame: Frame, grip: Grip, span: Span, way: Way): number {
  const sharp = sharpness(frame, way);
  return Math.max(0, ...spotsIn(frame, grip, span).map(([i, j]) => sharp[i][j]));
}

function edgesFrom(levels: number[][], uprights: number[][]): PointEdge[] {
  return levels.flatMap((ring, i) =>
    ring.flatMap((level, j) => {
      const edge = { ring: i, point: j, level, upright: uprights[i][j] };
      return edge.level || edge.upright ? [edge] : [];
    }),
  );
}

export function edged(frame: Frame, grip: Grip, span: Span, way: Way, value: number): Frame {
  const [levels, uprights] = [sharpness(frame, "level"), sharpness(frame, "upright")];
  for (const [i, j] of spotsIn(frame, grip, span)) (way === "level" ? levels : uprights)[i][j] = value;
  return { rings: frame.rings, edges: edgesFrom(levels, uprights) };
}

export const MAX_RINGS = 16;
export const MAX_RIBS = 32;
export const MIN_RIBS = 4;

/** 양쪽이 모두 선 날만 사이에 이어진다. */
const between = (a: number, b: number) => (a && b ? (a + b) / 2 : 0);
const inserted = <T>(list: T[], at: number, item: T) => [...list.slice(0, at), item, ...list.slice(at)];

/** 고리 `below`와 그 위 고리의 가운데에 고리를 더한다. 겉모양은 거의 그대로다. */
export function ringAdded(frame: Frame, below: number): Frame {
  const { rings } = frame;
  const { up } = netOf(frame);
  const [levels, uprights] = [sharpness(frame, "level"), sharpness(frame, "upright")];
  const ring = rings[0].map((_, j) => {
    const line = rings.map((points) => points[j]);
    return up.at(line, up.slopes(line, levels.map((l) => l[j])), [below, 0.5])[0].map(tidy) as Vec3;
  });
  return {
    rings: inserted(rings, below + 1, ring),
    edges: edgesFrom(
      inserted(levels, below + 1, ring.map(() => 0)),
      inserted(uprights, below + 1, ring.map((_, j) => between(uprights[below][j], uprights[below + 1][j]))),
    ),
  };
}

/** 세로줄 `before`와 그다음 줄의 가운데에 줄을 더한다. */
export function ribAdded(frame: Frame, before: number): Frame {
  const { rings } = frame;
  const { across } = netOf(frame);
  const [levels, uprights] = [sharpness(frame, "level"), sharpness(frame, "upright")];
  const next = (before + 1) % rings[0].length;
  return {
    rings: rings.map((ring, i) =>
      inserted(ring, before + 1, across.at(ring, across.slopes(ring, uprights[i]), [before, 0.5])[0].map(tidy) as Vec3),
    ),
    edges: edgesFrom(
      levels.map((l) => inserted(l, before + 1, between(l[before], l[next]))),
      uprights.map((u) => inserted(u, before + 1, 0)),
    ),
  };
}

const without = <T>(list: T[], at: number) => list.filter((_, i) => i !== at);

export function ringRemoved(frame: Frame, ring: number): Frame {
  const less = (way: Way) => without(sharpness(frame, way), ring);
  return { rings: without(frame.rings, ring), edges: edgesFrom(less("level"), less("upright")) };
}

export function ribRemoved(frame: Frame, rib: number): Frame {
  const less = (way: Way) => sharpness(frame, way).map((ring) => without(ring, rib));
  return { rings: frame.rings.map((ring) => without(ring, rib)), edges: edgesFrom(less("level"), less("upright")) };
}

/** 점을 더하거나 뺀 뒤에도 바깥 크기를 지킨다. */
export const keptSize = (shape: Freeform, frame: Frame): Freeform =>
  fitted({ ...shape, ...frame }, AXES.map((axis) => setSize(shape, axis)));

/** 마주 보는 두 쪽. 0이면 왼쪽과 오른쪽, 2이면 앞과 뒤. */
export type Mirror = 0 | 2;

export interface Pairing {
  /** 거울이 놓인 자리. */
  center: number;
  /** 세로줄마다 맞은편 줄의 번호. 거울 위의 줄이면 자기 번호다. */
  partner: number[];
}

/** 가장 잘 겹치는 맞은편을 찾는다. */
export function pairingOf({ rings }: Frame, axis: Mirror): Pairing {
  const n = rings[0].length;
  // 점과 같은 자리까지만 적어야 거듭 맞춰도 다른 점이 움직이지 않는다.
  const center = tidy(mean(rings.flat().map((p) => p[axis])));
  const partners = (turn: number) => rings[0].map((_, j) => (turn - j + 2 * n) % n);
  const cost = (partner: number[]) =>
    rings.reduce((sum, ring) => sum + ring.reduce((s, p, j) => {
      const d = sub(withAxis(p, axis, 2 * center - p[axis]), ring[partner[j]]);
      return s + dot(d, d);
    }, 0), 0);
  const all = rings[0].map((_, turn) => partners(turn));
  const costs = all.map(cost);
  return { center, partner: all[costs.indexOf(Math.min(...costs))] };
}

/** `lead` 줄이 있는 쪽을 따라 반대쪽을 맞춘다. */
export function mirrored(frame: Frame, axis: Mirror, { center, partner }: Pairing, lead: number): Frame {
  const { rings } = frame;
  const side = rings[0].map((_, j) => mean(rings.map((ring) => ring[j][axis])) - center);
  const toward = partner[lead] === lead || side[lead] >= side[partner[lead]] ? 1 : -1;
  // 끄는 줄은 거울을 넘어가도 반대쪽을 이끈다.
  const source = partner.map((other, j) => {
    if (j === lead || other === lead) return lead;
    return (side[j] - side[other]) * toward > 0 || (side[j] === side[other] && j < other) ? j : other;
  });
  const [levels, uprights] = [sharpness(frame, "level"), sharpness(frame, "upright")];
  const follow = (sharp: number[][]) => sharp.map((ring) => source.map((j) => ring[j]));
  return {
    rings: rings.map((ring) =>
      ring.map((_, j) => {
        const from = ring[source[j]];
        if (partner[j] === j) return withAxis(from, axis, center);
        return source[j] === j ? from : withAxis(from, axis, 2 * center - from[axis]);
      }),
    ),
    edges: edgesFrom(follow(levels), follow(uprights)),
  };
}

const SAME_MM = 0.05;

export function isMirrored(frame: Frame, axis: Mirror): boolean {
  const pairing = pairingOf(frame, axis);
  const other = mirrored(frame, axis, pairing, 0);
  return (
    other.rings.every((ring, i) => ring.every((p, j) => length(sub(p, frame.rings[i][j])) < SAME_MM)) &&
    JSON.stringify(other.edges) === JSON.stringify(edgesFrom(sharpness(frame, "level"), sharpness(frame, "upright")))
  );
}

/** 겉면을 바꾼다. 대칭을 지키고 있으면 `lead` 줄이 있는 쪽을 따라 반대쪽도 바뀐다. */
export function reshaped(shape: Freeform, next: Partial<Frame>, mirror: Mirror | null, lead: number): Freeform {
  const made = { ...shape, ...next };
  return mirror === null ? made : { ...made, ...mirrored(made, mirror, pairingOf(shape, mirror), lead) };
}

/** 대칭을 지키며 세로줄을 더하거나 뺀다. 맞은편에도 같은 일을 한다. */
export function ribChanged(frame: Frame, rib: number, adding: boolean, axis: Mirror | null): Frame {
  const change = adding ? ribAdded : ribRemoved;
  const n = frame.rings[0].length;
  if (axis === null) return change(frame, rib);
  const { partner, center } = pairingOf(frame, axis);
  // 더할 때는 줄이 아니라 줄 사이의 맞은편이다.
  const other = adding ? partner[(rib + 1) % n] : partner[rib];
  const [low, high] = [Math.min(rib, other), Math.max(rib, other)];
  const next = low === high ? change(frame, low) : change(change(frame, high), low);
  return mirrored(next, axis, { ...pairingOf(next, axis), center }, Math.min(rib, next.rings[0].length - 1));
}

/** 모양이 바뀐 뒤에도 남아 있는 점만 잡는다. */
export function gripIn(rings: Rings, { ring, point }: Grip): Grip {
  const known = Math.min(ring, rings.length - 1);
  return { ring: known, point: known === ring && point !== null && point < rings[0].length ? point : null };
}

/** 높이 y에서 가운데 축으로부터 +X와 -X 쪽 겉면까지의 거리. */
export function reachAt(frame: Frame, y: number): [number, number] {
  const { grid } = skinOf(frame);
  const slice = grid[0].map((first, j): Vec3 => {
    const above = grid.findIndex((row) => row[j][1] >= y);
    if (above === 0) return first;
    if (above < 0) return grid[grid.length - 1][j];
    const [a, b] = [grid[above - 1][j], grid[above][j]];
    return add(a, sub(b, a), (y - a[1]) / (b[1] - a[1]));
  });
  const hits = slice.flatMap((a, j) => {
    const b = slice[(j + 1) % slice.length];
    return a[2] > 0 === b[2] > 0 ? [] : [a[0] + ((0 - a[2]) / (b[2] - a[2])) * (b[0] - a[0])];
  });
  return [Math.max(0, ...hits), Math.max(0, ...hits.map((x) => -x))];
}

/** 바닥에서 y만큼 올라온 곳의 벽 두께. 어림한 값이다. */
export function thicknessAt({ rings, wallMm, rimMm }: Freeform, y: number): number {
  const share = Math.min(1, Math.max(0, y / ringHeight(rings, rings.length - 1)));
  return wallMm + ((rimMm ?? wallMm) - wallMm) * share;
}

/** 입구를 얇게 뽑을 때의 두께. */
export const rimFor = (wallMm: number) => Math.round(wallMm * 1.4) / 2;
