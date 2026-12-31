import assert from "node:assert/strict";
import { test } from "node:test";
import type { SceneObject } from "../src/bridge/model";
import { createShape } from "../src/features/objects/presets";
import { LESSONS, stepBack, toChoose, type Now } from "../src/features/tutorial/lessons";
import { cardAt, visiblePart } from "../src/features/tutorial/place";

const object = (id: string, kind: "coil" | "sweep" | "box", change: Partial<SceneObject> = {}) =>
  ({ id, coats: [], firing: null, mold: null, textures: [], touch: null, ...createShape(kind, [], null), ...change }) as SceneObject;
const now = (objects: SceneObject[], change: Partial<Now> = {}): Now => ({ objects, selectedIds: objects.slice(-1).map(({ id }) => id), turns: 0, guided: false, ...change });
const lesson = (key: string) => LESSONS.find((one) => one.key === key)!;
const at = (key: string) => LESSONS.indexOf(lesson(key));

const coil = object("a", "coil");
const handle = object("b", "sweep");
const joined = object("c", "coil", { generator: { type: "boolean", operation: "union", trimInside: true, parts: [coil, handle] } });

test("시킨 일을 해야 단계가 끝난다", () => {
  const empty = now([]);
  assert.ok(!lesson("add").done(empty, empty));
  assert.ok(!lesson("add").done(now([object("x", "box")]), empty), "다른 기물로는 끝나지 않는다");
  assert.ok(lesson("add").done(now([coil]), empty));

  const placed = now([coil]);
  assert.ok(!lesson("turn").done(placed, placed));
  assert.ok(lesson("turn").done({ ...placed, turns: 1 }, placed));

  assert.ok(!lesson("shape").done(placed, placed));
  const moved = now([{ ...coil, transform: { ...coil.transform, position: [9, 0, 0] } }]);
  assert.ok(!lesson("shape").done(moved, placed), "자리만 옮긴 것은 모양을 바꾼 것이 아니다");
  assert.ok(lesson("shape").done(now([{ ...coil, generator: { ...coil.generator, coilMm: 11 } as SceneObject["generator"] }]), placed));

  const both = now([coil, handle]);
  assert.ok(lesson("handle").done(both, placed) && !lesson("attach").done(both, placed));
  assert.ok(lesson("attach").done(now([joined]), both));
  assert.ok(!lesson("glaze").done(now([joined]), both));
  assert.ok(lesson("making").done(now([joined], { guided: true }), both));
});

test("만들던 것이 지워지면 만드는 단계로 돌아간다", () => {
  assert.equal(stepBack(at("glaze"), now([])), 0);
  assert.equal(stepBack(at("attach"), now([coil])), at("handle"));
  assert.equal(stepBack(at("attach"), now([joined])), at("attach"));
  assert.equal(stepBack(at("glaze"), now([joined])), at("glaze"));
});

test("고른 것이 풀리면 무엇을 골라야 하는지 안다", () => {
  const both = now([coil, handle]);
  assert.equal(toChoose(lesson("attach"), both), null);
  assert.equal(toChoose(lesson("attach"), { ...both, selectedIds: ["a"] }), handle);
  assert.equal(toChoose(lesson("handle"), now([coil], { selectedIds: [] })), coil);
  assert.equal(toChoose(lesson("handle"), now([coil, handle], { selectedIds: ["a", "b"] })), coil, "여러 개를 고른 것도 다시 고르게 한다");
  assert.equal(toChoose(lesson("turn"), now([coil], { selectedIds: [] })), null);
});

test("말풍선은 창을 벗어나지 않고 짚은 곳을 비킨다", () => {
  const [card, room] = [{ width: 300, height: 180 }, { width: 1200, height: 760 }];
  assert.deepEqual(cardAt({ left: 10, top: 20, width: 60, height: 50 }, "right", card, room), [86, 12]);
  const [x] = cardAt({ left: 912, top: 300, width: 288, height: 200 }, "left", card, room);
  assert.ok(x + card.width < 912);
  const [, y] = cardAt({ left: 196, top: 480, width: 500, height: 280 }, "above", card, room);
  assert.ok(y + card.height < 480);
});

test("패널 밖으로 밀려난 곳은 짚지 않는다", () => {
  const panel = { left: 900, top: 52, width: 288, height: 700 };
  assert.equal(visiblePart({ left: 910, top: 900, width: 200, height: 40 }, panel), null);
  assert.deepEqual(visiblePart({ left: 910, top: 700, width: 200, height: 200 }, panel), { left: 910, top: 700, width: 200, height: 52 });
});
