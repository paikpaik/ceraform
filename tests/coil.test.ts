import assert from "node:assert/strict";
import { test } from "node:test";
import type { Coil, Plan } from "../src/bridge/model";
import { overlay } from "../src/features/chat/shapes";
import { reachOf, thinnestOf, withKind, withPath, withPlan, withRow } from "../src/features/coil/coil";
import { canMold } from "../src/features/mold/mold";
import { bodyOf, spanX, takesLid } from "../src/features/objects/presets";

const pot = (): Coil => ({
  type: "coil",
  plan: null,
  path: [[40, 0], [50, 40], [35, 90]],
  coilMm: 10,
  tipMm: null,
  rows: [],
  baseMm: 8,
  smoothed: "none",
});
const near = (a: number, b: number, within = 0.02) => assert.ok(Math.abs(a - b) <= within, `${a} ≠ ${b}`);
const KINDS = ["rectangle", "polygon", "ellipse", "drawn"] as const;

test("바닥 모양을 바꿔도 벽의 첫 점은 바닥에 있고 기울기는 그대로다", () => {
  for (const kind of KINDS) {
    const next = withKind(pot(), kind);
    near(next.path[0][0], reachOf(next.plan!));
    near(next.path[2][0] - next.path[0][0], -5);
    const wide = withPath(next, [[next.path[0][0] + 10, 0], ...next.path.slice(1)]);
    near(reachOf(wide.plan!), wide.path[0][0], 0.05);
    assert.deepEqual(wide.path.slice(1), next.path.slice(1));
    assert.equal(withKind(next, "circle").plan, null);
  }
});

test("모서리가 옆을 보는 다각형은 둥글린 만큼 벽이 안에 있다", () => {
  const plan: Plan = { type: "polygon", sides: 6, diameterMm: 100, cornerMm: 0 };
  near(reachOf(plan), 50 / Math.cos(Math.PI / 6));
  const soft = reachOf({ ...plan, cornerMm: 20 });
  near(soft, 50 / Math.cos(Math.PI / 6) - 20 * (1 / Math.cos(Math.PI / 6) - 1), 0.5);
  // 세모의 오른쪽 벽은 꼭짓점이 아니라 비스듬한 변이다.
  const flat = reachOf({ ...plan, sides: 3 });
  assert.ok(flat > 50 && flat < 60, String(flat));
});

test("바닥을 넓히면 벽과 놓이는 자리가 따라간다", () => {
  const wide = withPlan(pot(), { type: "rectangle", widthMm: 160, depthMm: 90, cornerMm: 20 });
  assert.deepEqual(wide.path.map((p) => p[0]), [80, 90, 75]);
  assert.deepEqual(spanX(wide), [-95, 95]);
  near(bodyOf(wide)!.wallAt(5), 80);
  assert.equal(bodyOf({ ...wide, tipMm: 6 })!.height, 98);
  assert.ok(!canMold(wide) && canMold(pot()) && !takesLid(wide) && takesLid(pot()));
  assert.ok(takesLid(withPlan(pot(), { type: "ellipse", widthMm: 90, depthMm: 90 })));
});

test("줄의 굵기를 정하고 되돌린다", () => {
  const two = withRow(withRow(pot(), 5, 14), 2, 7);
  assert.deepEqual(two.rows, [{ row: 2, coilMm: 7 }, { row: 5, coilMm: 14 }]);
  assert.equal(thinnestOf(two), 7);
  assert.deepEqual(withRow(two, 2, null).rows, [{ row: 5, coilMm: 14 }]);
});

test("대화로 바꾼 바닥과 벽도 서로 맞는다", () => {
  const oval = overlay(pot(), { plan: { type: "ellipse", widthMm: 140, depthMm: 90 }, tipMm: 6 }) as Coil;
  assert.deepEqual(oval.plan, { type: "ellipse", widthMm: 140, depthMm: 90 });
  assert.deepEqual(oval.path.map((p) => p[0]), [70, 80, 65]);
  assert.equal(oval.tipMm, 6);
  const deeper = overlay(oval, { plan: { depthMm: 100 } }) as Coil;
  assert.deepEqual(deeper.path, oval.path);
  const taller = overlay(oval, { path: [[70, 0], [75, 120]] }) as Coil;
  assert.deepEqual(taller.plan, oval.plan);
  assert.equal((overlay(oval, { plan: null }) as Coil).plan, null);
  assert.throws(() => overlay(pot(), { plan: { widthMm: 100 } }), /plan\.type/);
});
