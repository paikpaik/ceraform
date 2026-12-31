import assert from "node:assert/strict";
import { test } from "node:test";
import type { Generator } from "../src/bridge/model";
import { WHEEL_TEMPLATES } from "../src/features/objects/presets";
import { hasCoils, isStill, shaken, startTouch, takesTouch, touchText } from "../src/features/touch/touch";
import { creasedGeometry } from "../src/features/viewport/shading";

const cup = WHEEL_TEMPLATES.wheelCup.generator;
const slab: Generator = { type: "box", widthMm: 120, heightMm: 8, depthMm: 80, wallMm: null };

test("손맛은 벽을 세운 기물에만 주고 크기에 맞는 세기로 시작한다", () => {
  assert.ok(takesTouch(cup) && !takesTouch(slab));
  const touch = startTouch(cup);
  assert.ok(touch.swayMm >= 0.5 && touch.swayMm <= 5 && touch.rimMm >= 0.5 && touch.rimMm <= 4);
  assert.equal(touch.coil, 0);
  assert.ok(!hasCoils(cup));
});

test("다시 흔들면 세기는 그대로이고 모양만 달라진다", () => {
  const touch = startTouch(cup);
  const next = shaken(touch);
  assert.notEqual(next.seed, touch.seed);
  assert.deepEqual({ ...next, seed: touch.seed }, touch);
  assert.equal(shaken({ ...touch, seed: 9999 }).seed, 1);
});

test("세기가 모두 0이면 반듯하다고 적는다", () => {
  const still = { swayMm: 0, rimMm: 0, coil: 0, seed: 3 };
  assert.ok(isStill(still));
  assert.equal(touchText(still, false), "없음");
  assert.equal(touchText({ ...still, rimMm: 2, coil: 0.4 }, true), "입구 2 mm · 코일 40%");
});

test("네모를 어느 대각선으로 나눠도 둥근 벽의 법선은 기울지 않는다", () => {
  const n = 32;
  const positions: number[] = [];
  for (let j = 0; j < 3; j++) {
    for (let i = 0; i < n; i++) {
      const a = (2 * Math.PI * i) / n;
      positions.push(40 * Math.cos(a), 10 * j, 40 * Math.sin(a));
    }
  }
  const indices: number[] = [];
  for (let j = 0; j < 2; j++) {
    for (let i = 0; i < n; i++) {
      const [a, b] = [j * n + i, j * n + ((i + 1) % n)];
      const [c, d] = [a + n, b + n];
      indices.push(...((i * 7 + j) % 3 ? [a, c, b, b, c, d] : [a, c, d, a, d, b]));
    }
  }
  const made = creasedGeometry({ positions: new Float32Array(positions), indices: new Uint32Array(indices) } as never);
  const [p, q] = [made.getAttribute("position"), made.getAttribute("normal")];
  for (let i = 0; i < p.count; i++) {
    const out = (p.getX(i) * q.getX(i) + p.getZ(i) * q.getZ(i)) / 40;
    assert.ok(out > 0.99999, `${out}`);
  }
});
