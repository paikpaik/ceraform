import type { Point } from "../../bridge/model";

export interface Span {
  from: Point;
  c1: Point;
  c2: Point;
  to: Point;
}

/**
 * 모든 점을 지나는 centripetal Catmull-Rom 곡선의 베지어 구간.
 * ceramic-geometry `sweep::spans`와 같은 식이어야 3D 모델과 편집기가 일치한다.
 */
export function smoothSpans(points: Point[]): Span[] {
  const gap = (a: Point, b: Point) => Math.sqrt(Math.hypot(b[0] - a[0], b[1] - a[1]));
  const middle = (a: Point, b: Point): Point => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  // near 쪽 조절점. 바깥 이웃 outer가 있을 때만 접선을 정할 수 있다.
  const control = (outer: Point | undefined, near: Point, far: Point): Point | null => {
    if (!outer) return null;
    const a = gap(outer, near);
    const b = gap(near, far);
    const at = (k: 0 | 1) =>
      (a * a * far[k] - b * b * outer[k] + (2 * a * a + 3 * a * b + b * b) * near[k]) /
      (3 * a * (a + b));
    return [at(0), at(1)];
  };
  return points.slice(1).map((to, i) => {
    const from = points[i];
    const start = control(points[i - 1], from, to);
    const end = control(points[i + 2], to, from);
    return {
      from,
      c1: start ?? middle(from, end ?? to),
      c2: end ?? middle(to, start ?? from),
      to,
    };
  });
}

export function spanMiddle({ from, c1, c2, to }: Span): Point {
  const at = (k: 0 | 1) => (from[k] + 3 * c1[k] + 3 * c2[k] + to[k]) / 8;
  return [at(0), at(1)];
}
