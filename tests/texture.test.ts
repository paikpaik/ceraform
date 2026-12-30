import assert from "node:assert/strict";
import { test } from "node:test";
import type { Generator, Pattern } from "../src/bridge/model";
import { texturesFrom, textureReport } from "../src/features/chat/textures";
import { WHEEL_TEMPLATES } from "../src/features/objects/presets";
import { moveTexture, pressureOf, spotsOf, startTexture, whereOf } from "../src/features/texture/texture";

const cup = WHEEL_TEMPLATES.wheelCup.generator;
const slab: Generator = { type: "box", widthMm: 120, heightMm: 8, depthMm: 80, wallMm: null };
const handle: Generator = {
  type: "sweep", path: [[0, 25], [28, 0], [0, -25]], widthMm: 16, thicknessMm: 8, end: null, section: "oval", flareMm: 0,
};
type Stamp = Extract<Pattern, { type: "stamp" }>;

test("새 문양은 고른 면에 맞는 크기와 자리로 시작한다", () => {
  const stamp = startTexture("stamp", cup);
  assert.equal(whereOf(stamp), "outside");
  const { sizeMm, columns, rows } = stamp.pattern as Stamp;
  assert.ok(sizeMm * columns < Math.PI * 84, "한 바퀴를 넘어 겹친다");
  assert.ok(rows * sizeMm + stamp.lowMm + stamp.highMm < 90);
  assert.ok(stamp.lowMm > startTexture("comb", cup).lowMm, "도장이 둥근 바닥으로 말려 들어간다");
  const floor = moveTexture(stamp, cup, "floor");
  assert.equal(whereOf(floor), "floor");
  assert.equal(floor.depthMm, stamp.depthMm);
});

test("문양을 넣을 수 있는 면은 형상마다 다르다", () => {
  assert.deepEqual(spotsOf(cup).map((s) => s.value), ["outside", "inside", "floor"]);
  assert.deepEqual(spotsOf(slab).map((s) => s.value), ["outside", "top"]);
  assert.deepEqual(spotsOf(handle), []);
});

test("그림은 무늬가 눌리게 읽고, 어두운 바탕은 뒤집고, 여백은 누르지 않는다", () => {
  const n = 8;
  const picture = (ground: number, mark: number) =>
    Uint8ClampedArray.from({ length: 4 * n * n }, (_, i) => {
      const [x, y] = [(i >> 2) % n, Math.floor((i >> 2) / n)];
      return i % 4 === 3 ? 255 : x >= 3 && x <= 4 && y >= 3 && y <= 4 ? mark : ground;
    });
  const at = (hex: string, x: number, y: number) => hex.slice(2 * (y * n + x), 2 * (y * n + x) + 2);
  for (const [ground, mark] of [[255, 0], [0, 255], [200, 90]]) {
    const pressed = pressureOf(picture(ground, mark), n, [0, 0, n, n]);
    assert.equal(pressed.length, 2 * n * n);
    assert.deepEqual([at(pressed, 3, 3), at(pressed, 1, 1)], ["ff", "00"]);
  }
  assert.throws(() => pressureOf(picture(128, 128), n, [0, 0, n, n]), RangeError);
});

test("대화에서 준 값만 바꾸고 그림 도장은 지킨다", () => {
  const [comb] = texturesFrom([{ type: "comb", waveMm: 3 }], cup, []);
  assert.deepEqual(comb, { ...startTexture("comb", cup), pattern: { ...startTexture("comb", cup).pattern, waveMm: 3 } });
  const mine = startTexture("stamp", cup);
  (mine.pattern as Stamp).motif = { type: "image", pixels: "00".repeat(96 * 96) };
  const report = textureReport(mine);
  assert.ok(JSON.stringify(report).length < 400, "그림의 칸까지 대화로 보낸다");
  const [kept] = texturesFrom([{ ...report, depthMm: 2 }], cup, [mine]);
  assert.deepEqual(kept, { ...mine, depthMm: 2 });
  assert.throws(() => texturesFrom([{ type: "stamp", motif: "image" }], cup, []));
  assert.throws(() => texturesFrom([{ type: "comb" }], handle, []));
  assert.throws(() => texturesFrom([{ type: "comb", where: "top" }], cup, []));
});
