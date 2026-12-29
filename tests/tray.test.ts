import assert from "node:assert/strict";
import { test } from "node:test";
import type { Tray } from "../src/bridge/model";
import { overlay } from "../src/features/chat/shapes";
import { layoutCuts, planSize, reshape, settle, splitCell, withCuts, withoutCut } from "../src/features/tray/tray";

const plate = (): Tray => ({
  type: "tray",
  plan: { type: "rectangle", widthMm: 260, depthMm: 190, cornerMm: 45 },
  heightMm: 28,
  leanDeg: 10,
  wallMm: 6,
  floorMm: 6,
  lipMm: 3,
  filletMm: 8,
  edgeMm: 2,
  dividers: { heightMm: 22, thicknessMm: 6, cornerMm: 16, cuts: [{ cell: 0, angleDeg: 0, atMm: -13 }] },
});

test("칸막이를 빼면 뒤 칸막이가 합쳐진 칸을 따라간다", () => {
  const cuts = [
    { cell: 0, angleDeg: 0, atMm: 0 },
    { cell: 1, angleDeg: 90, atMm: 5 },
    { cell: 2, angleDeg: 90, atMm: 40 },
  ];
  assert.deepEqual(withoutCut(cuts, 0).map((c) => c.cell), [0, 1]);
  assert.deepEqual(withoutCut(cuts, 1).map((c) => c.cell), [0, 1]);
  assert.deepEqual(withoutCut(cuts, 2).map((c) => c.cell), [0, 1]);
  assert.equal(withCuts(plate(), []).dividers, null);
});

test("바닥 모양을 바꿔도 크기를 지킨다", () => {
  const { plan } = plate();
  for (const type of ["ellipse", "drawn", "rectangle"] as const) {
    const [width, depth] = planSize(reshape(plan, type));
    assert.ok(Math.abs(width - 260) < 1 && Math.abs(depth - 190) < 1, type);
  }
  assert.equal(planSize(reshape(plan, "polygon"))[1], 190);
});

test("두께와 높이를 바꾸면 매인 값이 따라온다", () => {
  const before = plate();
  assert.equal(settle(before, { ...before, wallMm: 5 }).lipMm, 2.5);
  assert.equal(settle(before, { ...before, wallMm: 5, lipMm: 1 }).lipMm, 1);
  assert.equal(settle(before, { ...before, heightMm: 22 }).dividers!.heightMm, 18);
  assert.equal(settle(before, { ...before, heightMm: 40 }).dividers!.heightMm, 22);
});

test("칸을 나누면 그 칸의 가운데에 칸막이가 선다", () => {
  const tray = withCuts(plate(), layoutCuts(plate(), 2));
  const next = splitCell(tray, 1, [[10, -80], [110, -80], [110, 60], [10, 60]], 0);
  assert.deepEqual(next.dividers!.cuts[1], { cell: 1, angleDeg: 0, atMm: -10 });
});

test("대화로 바닥 모양과 칸막이를 바꾼다", () => {
  const round = overlay(plate(), { plan: { type: "ellipse", widthMm: 200 }, dividers: null }) as Tray;
  assert.deepEqual(round.plan, { type: "ellipse", widthMm: 200, depthMm: 190 });
  const halves = overlay(round, { dividers: { cuts: [{ cell: 0, angleDeg: 90, atMm: 0 }] } }) as Tray;
  assert.equal(halves.dividers!.cuts.length, 1);
  const tall = overlay(round, { heightMm: 80, dividers: { cuts: [{ cell: 0, angleDeg: 90, atMm: 0 }] } }) as Tray;
  assert.equal(tall.dividers!.heightMm, 62);
  assert.equal((overlay(halves, { dividers: { cuts: [] } }) as Tray).dividers, null);
  assert.throws(() => overlay(round, { plan: { type: "star" } }), /plan\.type/);
  assert.throws(() => overlay(round, { plan: { cornerMm: 3 } }), /바꿀 수 있는 값/);
});
