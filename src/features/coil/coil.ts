import type { Coil, Plan, Point } from "../../bridge/model";
import { cornersOf, reshape } from "../tray/tray";

const fine = (value: number) => Math.round(value * 100) / 100;

/** 가운데에서 +X 쪽 벽까지의 거리. 옆에서 본 벽 중심선의 첫 점이 여기에 온다. */
export function reachOf(plan: Plan): number {
  if (plan.type === "ellipse") return plan.widthMm / 2;
  const line = rounded(cornersOf(plan), plan.cornerMm);
  const hits = line.flatMap(([x, z], i) => {
    const [nx, nz] = line[(i + 1) % line.length];
    return z > 0 === nz > 0 ? [] : [x + ((nx - x) * z) / (z - nz)];
  });
  const far = Math.max(...hits);
  return far > 0 ? far : Math.max(...line.map((p) => p[0]));
}

/** 가운데에서 -X 쪽 벽이 +X 쪽 벽보다 더 떨어진 거리. */
export const leftOf = (plan: Extract<Plan, { type: "drawn" }>) =>
  reachOf({ ...plan, outline: plan.outline.map(([x, z]): Point => [-x, z]) }) - reachOf(plan);

/** 모서리를 둥글린 둘레를 어림한다. */
function rounded(points: Point[], radius: number): Point[] {
  if (radius <= 0) return points;
  return points.flatMap((corner, i) => {
    const toward = (to: Point) => {
      const [dx, dz] = [to[0] - corner[0], to[1] - corner[1]];
      const length = Math.hypot(dx, dz) || 1;
      return { x: dx / length, z: dz / length, length };
    };
    const [a, b] = [toward(points.at(i - 1)!), toward(points[(i + 1) % points.length])];
    const half = Math.acos(Math.min(1, Math.max(-1, a.x * b.x + a.z * b.z))) / 2;
    const cut = Math.min(radius / Math.tan(half), a.length / 2, b.length / 2);
    return [0, 0.25, 0.5, 0.75, 1].map((t): Point => {
      const [from, to] = [cut * (1 - t) ** 2, cut * t ** 2];
      return [corner[0] + a.x * from + b.x * to, corner[1] + a.z * from + b.z * to];
    });
  });
}

function scaled(plan: Plan, k: number): Plan {
  const by = (value: number) => fine(value * k);
  switch (plan.type) {
    case "ellipse":
      return { ...plan, widthMm: by(plan.widthMm), depthMm: by(plan.depthMm) };
    case "rectangle":
      return { ...plan, widthMm: by(plan.widthMm), depthMm: by(plan.depthMm), cornerMm: by(plan.cornerMm) };
    case "polygon":
      return { ...plan, diameterMm: by(plan.diameterMm), cornerMm: by(plan.cornerMm) };
    case "drawn":
      return { ...plan, outline: plan.outline.map(([x, z]): Point => [by(x), by(z)]), cornerMm: by(plan.cornerMm) };
  }
}

/** 둥근 바닥에서 시작할 때의 둘레. */
export const circleOf = (coil: Pick<Coil, "path">): Plan => ({
  type: "ellipse",
  widthMm: fine(2 * coil.path[0][0]),
  depthMm: fine(2 * coil.path[0][0]),
});

/** 바닥 모양을 바꾸고, 벽은 기울기를 지킨 채 새 바닥을 따라 옮긴다. */
export function withPlan(coil: Coil, plan: Plan | null): Coil {
  if (!plan) return { ...coil, plan };
  const shift = reachOf(plan) - coil.path[0][0];
  return { ...coil, plan, path: coil.path.map(([x, y]): Point => [fine(x + shift), y]) };
}

/** 바닥의 종류를 바꾼다. 원에서 타원으로 갈 때는 눈에 띄게 납작하게 만든다. */
export function withKind(coil: Coil, kind: Plan["type"] | "circle"): Coil {
  if (kind === "circle") return withPlan(coil, null);
  if (coil.plan) return withPlan(coil, reshape(coil.plan, kind));
  const circle = circleOf(coil);
  if (circle.type === "ellipse" && kind === "ellipse") {
    return withPlan(coil, { ...circle, depthMm: Math.round(circle.depthMm * 0.7) });
  }
  return withPlan(coil, reshape(circle, kind));
}

/** 벽 중심선을 바꾼다. 바닥의 점을 옮기면 바닥도 같은 비율로 커지거나 작아진다. */
export function withPath(coil: Coil, path: Point[]): Coil {
  const k = path[0][0] / coil.path[0][0];
  if (!coil.plan || k === 1 || !(k > 0) || !Number.isFinite(k)) return { ...coil, path };
  return { ...coil, path, plan: scaled(coil.plan, k) };
}

/** 한 줄의 굵기를 따로 정한다. null이면 다른 줄을 따른다. */
export function withRow(coil: Coil, row: number, coilMm: number | null): Coil {
  const others = coil.rows.filter((r) => r.row !== row);
  const rows = coilMm === null ? others : [...others, { row, coilMm }].sort((a, b) => a.row - b.row);
  return { ...coil, rows };
}

/** 첫 줄의 굵기. 바닥 밑면은 여기서 반지름만큼 아래다. */
export const firstOf = (coil: Coil) => coil.rows.find((r) => r.row === 1)?.coilMm ?? coil.coilMm;

/** 가장 가는 줄의 굵기. */
export const thinnestOf = (coil: Coil) =>
  Math.min(coil.coilMm, coil.tipMm ?? coil.coilMm, ...coil.rows.map((r) => r.coilMm));

/** 위로 갈수록 가늘게 쌓을 때 처음 권하는 굵기. */
export const tipFor = (coilMm: number) => Math.max(3, Math.round(coilMm * 1.4) / 2);

/** 대화로 바꾼 값에서 바닥과 벽이 서로 맞도록 고친다. */
export function settleCoil(before: Coil, after: Coil): Coil {
  const same = (key: "plan" | "path") => JSON.stringify(before[key]) === JSON.stringify(after[key]);
  if (!after.plan || !Array.isArray(after.path?.[0])) return after;
  if (!same("plan")) return withPlan(after, after.plan);
  return same("path") ? after : withPath({ ...after, path: before.path }, after.path);
}
