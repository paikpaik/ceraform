import assert from "node:assert/strict";
import { test } from "node:test";
import type { Freeform, SceneObject } from "../src/bridge/model";
import { overlay } from "../src/features/chat/shapes";
import { baseSize, freeform } from "./freeform.shape";
import { extentOf, gripIn, moved, reachAt, resized, ringHeight, ringLifted, ringResized, ringSize, setSize, sizeOf, skinOf, thickened, type Axis } from "../src/features/freeform/freeform";
import { takesFeet } from "../src/features/feet/feet";
import { canMold } from "../src/features/mold/mold";
import { bodyOf, createShape, isVessel, takesLid } from "../src/features/objects/presets";
import { spotsOf, thicknessOf } from "../src/features/texture/texture";

const near = (a: number, b: number, within = 0.01) => assert.ok(Math.abs(a - b) <= within, `${a} ≠ ${b}`);
const AXES: Axis[] = [0, 1, 2];

test("곧은 원통은 준 크기 그대로이고 입술만큼 높다", () => {
  const pot = freeform([40, 40, 40], [0, 40, 80]);
  near(sizeOf(pot, 0), 80, 0.1);
  near(sizeOf(pot, 1), 83);
  near(reachAt(pot.rings, 50)[0], 40, 0.1);
  near(bodyOf(pot)!.wallAt(50), 37, 0.1);
});

test("곡선은 모든 점을 지난다", () => {
  const { rings } = baseSize();
  const { around, upward } = skinOf(rings);
  rings.forEach((ring, i) =>
    ring.forEach((p, j) => {
      for (const line of [around[i], upward[j]]) near(Math.min(...line.map((q) => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]))), 0, 1e-6);
    }),
  );
});

test("바깥 크기를 바꾸면 그 방향만 정확히 바뀐다", () => {
  const shape = baseSize();
  for (const axis of AXES) {
    for (const target of [70, 143.5, 260]) {
      const next = resized(shape, axis, target);
      AXES.forEach((k) => near(sizeOf(next, k), k === axis ? target : sizeOf(shape, k)));
      assert.ok(next.rings[0].every((p) => p[1] === 0));
    }
    // 너비와 깊이는 제자리에서 늘어난다.
    if (axis !== 1) near(extentOf(resized(shape, axis, 200), axis)[0] + extentOf(resized(shape, axis, 200), axis)[1], extentOf(shape, axis)[0] + extentOf(shape, axis)[1], 1);
  }
});

test("벽 두께를 바꿔도 바깥 크기는 그대로다", () => {
  const shape = baseSize();
  for (const walls of [{ wallMm: 9 }, { rimMm: 3 }, { wallMm: 4, rimMm: null }]) {
    const next = thickened(shape, walls);
    AXES.forEach((axis) => near(sizeOf(next, axis), sizeOf(shape, axis)));
  }
});

test("크기를 거듭 고쳐도 정한 값이 남는다", () => {
  const start = baseSize();
  let shape: Freeform = { ...start, rings: moved(start.rings, { ring: 3, point: 7 }, [66, 71, 35.49], false) };
  for (const [axis, size] of [[0, 150], [2, 100], [1, 95]] as [Axis, number][]) shape = resized(shape, axis, size);
  for (const wallMm of [7, 5, 6.5, 8, 7]) shape = thickened(shape, { wallMm });
  assert.deepEqual(AXES.map((axis) => setSize(shape, axis)), [150, 95, 100]);
});

test("고리의 크기와 높이를 따로 바꾼다", () => {
  const { rings } = baseSize();
  const wide = ringResized(rings, 2, 0, 160);
  near(ringSize(wide, 2, 0), 160);
  assert.deepEqual(wide.filter((_, i) => i !== 2), rings.filter((_, i) => i !== 2));
  near(ringHeight(ringLifted(rings, 4, 100), 4), 100);
});

test("점 하나나 고리째 옮기고 바닥은 떠나지 않는다", () => {
  const { rings } = baseSize();
  const [x, y, z] = rings[2][3];
  const one = moved(rings, { ring: 2, point: 3 }, [x + 4, y - 2, z], false);
  assert.deepEqual(one[2][3], [x + 4, y - 2, z]);
  assert.deepEqual(one[2][4], rings[2][4]);
  const all = moved(rings, { ring: 2, point: 3 }, [x + 4, y - 2, z], true);
  all[2].forEach((p, j) => near(p[0], rings[2][j][0] + 4) );
  const low = moved(rings, { ring: 0, point: 1 }, [10, 30, -20], false);
  assert.deepEqual(low[0][1], [10, 0, -20]);
  assert.equal(moved(rings, { ring: 1, point: null }, [0, 0, 0], true), rings);
});

test("점을 누르거나 올리면 위아래 점이 밀려 차례가 지켜진다", () => {
  const { rings } = baseSize();
  const [x, top, z] = rings[4][6];
  const heights = (made: typeof rings, j: number) => made.map((ring) => ring[j][1]);
  const rising = (levels: number[]) => levels.every((y, i) => i === 0 || y > levels[i - 1]);
  // 조금 움직이면 이웃은 그대로다.
  assert.deepEqual(moved(rings, { ring: 4, point: 6 }, [x, top - 5, z], false).slice(0, 4), rings.slice(0, 4));
  for (const y of [60, 40, 20, 5]) {
    const low = moved(rings, { ring: 4, point: 6 }, [x, y, z], false);
    assert.equal(low[4][6][1], y);
    assert.ok(rising(heights(low, 6)), `${heights(low, 6)}`);
    assert.deepEqual(heights(low, 5), heights(rings, 5));
    low.slice(0, 4).forEach((ring, i) => assert.deepEqual([ring[6][0], ring[6][2]], [rings[i][6][0], rings[i][6][2]]));
  }
  assert.ok(rising(heights(moved(rings, { ring: 1, point: 6 }, [x, 90, z], false), 6)));
  rings[0].forEach((_, j) => assert.ok(rising(heights(ringLifted(rings, 4, 30), j))));
});

test("줄어든 모양에서는 남은 고리만 고른다", () => {
  const { rings } = baseSize();
  assert.deepEqual(gripIn(rings, { ring: 9, point: 2 }), { ring: 4, point: null });
  assert.deepEqual(gripIn(rings, { ring: 1, point: 7 }), { ring: 1, point: 7 });
  assert.deepEqual(gripIn(rings, { ring: 1, point: 8 }), { ring: 1, point: null });
});

test("기물로 쓰이되 뚜껑과 몰드는 만들지 않는다", () => {
  const shape = baseSize();
  assert.ok(isVessel(shape) && takesFeet(shape));
  assert.ok(!takesLid(shape) && !canMold(shape));
  assert.equal(spotsOf(shape).length, 3);
  assert.equal(thicknessOf({ ...shape, rimMm: 4 }), 4);
  const host = { id: "a", name: "몸통", transform: { position: [10, 0, 5], rotationQuaternion: [0, 0, 0, 1] }, generator: shape } as unknown as SceneObject;
  const height = extentOf(shape, 1)[1];
  const [right, left] = reachAt(shape.rings, height / 2);
  near(createShape("sweep", [host], host).transform.position[0], 10 + right - 3, 0.1);
  // 물대는 좌우가 달라도 왼쪽 벽에 붙는다.
  const spout = createShape("spout", [host], host).transform.position[0];
  assert.ok(Math.abs(10 - left + 3 - spout) < 3, `${spout} ${left}`);
});

test("대화에서 일부 값만 바꾼다", () => {
  const next = overlay(baseSize(), { rimMm: 4, cornerMm: 3 }) as Freeform;
  assert.equal(next.rimMm, 4);
  assert.deepEqual(next.rings, baseSize().rings);
  assert.throws(() => overlay(baseSize(), { heightMm: 50 }), /rings/);
});
