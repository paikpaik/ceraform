import assert from "node:assert/strict";
import { test } from "node:test";
import type { Feet, Generator, SceneObject } from "../src/bridge/model";
import { overlay } from "../src/features/chat/shapes";
import { changeKind, feetDrop, feetFor, grounded, takesFeet } from "../src/features/feet/feet";
import { WHEEL_TEMPLATES } from "../src/features/objects/presets";

const box: Generator = { type: "box", widthMm: 160, depthMm: 100, heightMm: 40, wallMm: 5 };
const still = { position: [0, 0, 0], rotationQuaternion: [0, 0, 0, 1] } as SceneObject["transform"];

const on = (body: Generator, feet: Feet): Generator => ({
  type: "boolean",
  operation: "union",
  trimInside: true,
  parts: [body, feet].map((generator, i) => ({ name: String(i), transform: still, generator })),
});
const object = (generator: Generator, transform = still): SceneObject => ({
  id: "a", name: "a", transform, generator, coats: [], firing: null, mold: null, textures: [], touch: null,
});

test("다리는 네모난 바닥에 넷, 둥근 바닥에 셋으로 시작한다", () => {
  const count = (body: Generator) => {
    const { form } = feetFor("round", body);
    return form.type === "legs" && form.count;
  };
  assert.equal(count(box), 4);
  assert.equal(count(WHEEL_TEMPLATES.wheelVase.generator), 3);
});

test("깎은 굽이나 붙인 굽이 있으면 또 붙이지 않는다", () => {
  assert.ok(takesFeet(box));
  assert.ok(!takesFeet(WHEEL_TEMPLATES.wheelCup.generator));
  assert.ok(!takesFeet(on(box, feetFor("ring", box))));
  assert.ok(!takesFeet(feetFor("ring", box)));
});

test("굽 높이를 바꾸면 객체가 자신의 위쪽으로 그만큼 옮겨진다", () => {
  const low = feetFor("ring", box);
  const high = { ...low, heightMm: low.heightMm + 10 };
  const half = Math.SQRT1_2;
  // Z축으로 90도 누운 객체의 위쪽은 -X다.
  const lying = { position: [5, 6, 7], rotationQuaternion: [0, 0, half, half] } as SceneObject["transform"];
  const [x, y, z] = grounded(object(on(box, low), lying), object(on(box, high), lying)).transform.position;
  assert.deepEqual([x, y, z].map((v) => Math.round(v * 1e6) / 1e6), [-5, 6, 7]);
  assert.equal(grounded(object(on(box, high)), object(box)).transform.position[1], -feetDrop(on(box, high)));
  // 직접 옮긴 자리는 지킨다.
  const moved = { ...still, position: [0, 50, 0] } as SceneObject["transform"];
  assert.equal(grounded(object(on(box, low)), object(on(box, high), moved)).transform.position[1], 50);
});

test("종류를 바꿔도 자리와 두께는 이어진다", () => {
  const ring = { ...feetFor("ring", box), insetMm: 12, leanDeg: 8 };
  const slab = changeKind(ring, "slab");
  assert.ok(slab.form.type === "legs" && ring.form.type === "ring" && slab.form.thicknessMm === ring.form.widthMm);
  assert.deepEqual([slab.insetMm, slab.leanDeg], [12, 8]);
  assert.equal(changeKind(slab, "ball").leanDeg, 0);
});

test("대화로 준 종류와 값만 바뀐다", () => {
  const ring = feetFor("ring", box);
  const cut = overlay(ring, { form: { notches: { count: 5 } } }) as Feet;
  assert.ok(cut.form.type === "ring" && cut.form.notches?.count === 5 && cut.form.notches.widthMm > 0);
  const legs = overlay(ring, { form: { type: "legs", shape: "slab", count: 4 }, heightMm: 30 }) as Feet;
  assert.ok(legs.form.type === "legs" && legs.form.shape === "slab" && legs.form.count === 4);
  assert.equal(legs.heightMm, 30);
  assert.throws(() => overlay(ring, { form: { type: "wheels" } }));
  assert.throws(() => overlay(ring, { form: { tipMm: 3 } }));
});
