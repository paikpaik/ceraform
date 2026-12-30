import type { Freeform, Vec3 } from "../../bridge/model";

// 겉면과 입술은 crates/ceramic-geometry/src/freeform.rs와 같은 식으로 계산한다.

export type Rings = Vec3[][];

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

const add = (a: Vec3, b: Vec3, k: number): Vec3 => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const sub = (a: Vec3, b: Vec3) => add(a, b, -1);
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const length = (v: Vec3) => Math.sqrt(dot(v, v));
const unit = (v: Vec3) => add([0, 0, 0], v, 1 / Math.max(length(v), 1e-9));
const mean = (values: number[]) => values.reduce((sum, v) => sum + v, 0) / values.length;

/** 매듭에서의 값을 지나고 두 번째 미분까지 이어지는 삼차 스플라인. */
class Spline {
  private knots = [0];
  private rows: number[][];

  constructor(gaps: number[], closed: boolean) {
    for (const gap of gaps) this.knots.push(this.knots[this.knots.length - 1] + gap);
    const n = closed ? gaps.length : gaps.length + 1;
    const rows = Array.from({ length: n }, () => new Array<number>(2 * n).fill(0));
    gaps.forEach((gap, a) => {
      const b = (a + 1) % n;
      for (const [row, other] of [[a, b], [b, a]]) {
        rows[row][row] += 2 / gap;
        rows[row][other] += 1 / gap;
        rows[row][n + b] += 3 / (gap * gap);
        rows[row][n + a] -= 3 / (gap * gap);
      }
    });
    for (let i = 0; i < n; i++) {
      const pivot = rows[i][i];
      rows[i] = rows[i].map((v) => v / pivot);
      rows.forEach((row, k) => {
        const by = row[i];
        if (k !== i && by !== 0) rows[k] = row.map((v, c) => v - by * rows[i][c]);
      });
    }
    this.rows = rows.map((row) => row.slice(n));
  }

  slopes(values: Vec3[]): Vec3[] {
    return this.rows.map((row) => row.reduce<Vec3>((sum, k, i) => add(sum, values[i], k), [0, 0, 0]));
  }

  /** i번째 매듭에서 t만큼 간 곳의 값과 기울기. t는 다음 매듭에서 1이다. */
  at(values: Vec3[], slopes: Vec3[], [i, t]: [number, number]): [Vec3, Vec3] {
    const h = this.knots[i + 1] - this.knots[i];
    const j = (i + 1) % values.length;
    const mix = (a: number, ma: number, b: number, mb: number) =>
      add(add(add(add([0, 0, 0], values[i], a), slopes[i], ma), values[j], b), slopes[j], mb);
    const [t2, t3] = [t * t, t * t * t];
    return [
      mix(2 * t3 - 3 * t2 + 1, (t3 - 2 * t2 + t) * h, 3 * t2 - 2 * t3, (t3 - t2) * h),
      mix((6 * t2 - 6 * t) / h, 3 * t2 - 4 * t + 1, (6 * t - 6 * t2) / h, 3 * t2 - 2 * t),
    ];
  }
}

interface Skin {
  /** 아래에서 위로 한 줄씩 나눈 겉면의 점. */
  grid: Vec3[][];
  /** 입구 둘레의 점과 입술이 솟는 방향, 바깥 방향. */
  brim: { at: Vec3; up: Vec3; out: Vec3 }[];
  /** 고리를 지나는 닫힌 곡선. */
  around: Vec3[][];
  /** 같은 번호의 점을 아래에서 위로 잇는 곡선. */
  upward: Vec3[][];
}

const skins = new WeakMap<Rings, Skin>();

export function skinOf(rings: Rings): Skin {
  const known = skins.get(rings);
  if (known) return known;
  const count = rings[0].length;
  const near = (a: Vec3, b: Vec3) => Math.sqrt(length(sub(b, a)));
  const aroundGaps = rings[0].map((_, j) => mean(rings.map((ring) => near(ring[j], ring[(j + 1) % count]))));
  const upGaps = rings.slice(1).map((ring, i) => mean(ring.map((p, j) => near(rings[i][j], p))));
  const spots = (gaps: number[]) =>
    gaps.flatMap((gap, i) => {
      const steps = Math.min(STEPS[1], Math.max(STEPS[0], Math.ceil((gap * gap) / STEP_MM)));
      return Array.from({ length: steps }, (_, s): [number, number] => [i, s / steps]);
    });
  const [across, up] = [new Spline(aroundGaps, true), new Spline(upGaps, false)];
  const slopes = rings.map((ring) => across.slopes(ring));
  const heights: [number, number][] = [...spots(upGaps), [upGaps.length - 1, 1]];
  const top = heights[heights.length - 1];
  const columns = spots(aroundGaps).map((u) => {
    const pairs = rings.map((ring, i) => across.at(ring, slopes[i], u));
    const [points, sides] = [pairs.map(([p]) => p), pairs.map(([, side]) => side)];
    const rises = up.slopes(points);
    const [at, rise] = up.at(points, rises, top);
    const [side] = up.at(sides, up.slopes(sides), top);
    return { points, line: heights.map((v) => up.at(points, rises, v)[0]), brim: { at, up: unit(rise), out: unit(cross(side, rise)) } };
  });
  let rises = columns.map(({ brim }) => brim.up);
  for (let i = 0; i < LIP_SMOOTHING; i++) {
    const n = rises.length;
    rises = rises.map((up, j) => add(add(add([0, 0, 0], up, 0.5), rises[(j + 1) % n], 0.25), rises[(j + n - 1) % n], 0.25));
  }
  const skin = {
    grid: heights.map((_, i) => columns.map(({ line }) => line[i])),
    brim: columns.map(({ brim: { at, out } }, j) => ({ at, out, up: unit(add(rises[j], out, -dot(rises[j], out))) })),
    around: rings.map((_, i) => columns.map(({ points }) => points[i])),
    upward: rings[0].map((_, j) => {
      const line = rings.map((ring) => ring[j]);
      const rises = up.slopes(line);
      return heights.map((v) => up.at(line, rises, v)[0]);
    }),
  };
  skins.set(rings, skin);
  return skin;
}

const boundsOf = (points: Vec3[], axis: Axis): [number, number] => {
  let [low, high] = [Infinity, -Infinity];
  for (const p of points) [low, high] = [Math.min(low, p[axis]), Math.max(high, p[axis])];
  return [low, high];
};

/** 반원 입술까지 넣은 기물의 범위. */
export function extentOf({ rings, wallMm, rimMm }: Freeform, axis: Axis): [number, number] {
  const { grid, brim } = skinOf(rings);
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
export const ringSize = (rings: Rings, ring: number, axis: 0 | 2) => spanOf(boundsOf(skinOf(rings).around[ring], axis));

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

const withRing = (rings: Rings, ring: number, change: (point: Vec3) => Vec3) =>
  rings.map((points, i) => (i === ring ? points.map(change) : points));

export function ringResized(rings: Rings, ring: number, axis: 0 | 2, target: number): Rings {
  const center = mean(boundsOf(skinOf(rings).around[ring], axis));
  return reach(
    target,
    (scale) => withRing(rings, ring, (p) => withAxis(p, axis, center + (p[axis] - center) * scale)),
    (made) => ringSize(made, ring, axis),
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

/** 점을 옮긴다. whole이면 그 점이 든 고리가 통째로 따라간다. 맨 아래 고리는 바닥을 떠나지 않는다. */
export function moved(rings: Rings, { ring, point }: Grip, to: Vec3, whole: boolean): Rings {
  if (point === null) return rings;
  const by = sub(to, rings[ring][point]);
  const held = (j: number) => whole || j === point;
  const beside: Vec3 = [by[0], 0, by[2]];
  return lifted(rings, ring, ring === 0 ? 0 : by[1], held).map((points, i) =>
    i === ring ? points.map((p, j) => (held(j) ? (add(p, beside, 1).map(tidy) as Vec3) : p)) : points,
  );
}

/** 모양이 바뀐 뒤에도 남아 있는 점만 잡는다. */
export function gripIn(rings: Rings, { ring, point }: Grip): Grip {
  const known = Math.min(ring, rings.length - 1);
  return { ring: known, point: known === ring && point !== null && point < rings[0].length ? point : null };
}

/** 높이 y에서 가운데 축으로부터 +X와 -X 쪽 겉면까지의 거리. */
export function reachAt(rings: Rings, y: number): [number, number] {
  const { grid } = skinOf(rings);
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
