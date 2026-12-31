import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Generator, Making, PieceSummary, Project, SceneObject } from "../src/bridge/model";
import type { Caution } from "../src/features/inspector/cautions";
import { additions, slabsFor, spreadAt, thickBowl, upTo } from "../src/features/making/stages";
import { lifts, notYet, stepsOf } from "../src/features/making/steps";

const project = (id: string) => JSON.parse(readFileSync(`src-tauri/examples/${id}.ceramic`, "utf8")) as Project;
const size = { width: 160, height: 100, depth: 160 };
const making = (more: Partial<Making> = {}): Making => ({
  inspection: {
    finished: size, forming: size, finishedVolumeCm3: 200, formingVolumeCm3: 280, clayVolumeCm3: 280, clayMassG: 500,
    capacityMl: 500, spillsAtMm: null, coils: null, trappedVoids: 0, tipsAtDeg: null,
  },
  wallMm: [5, 5], floorMm: 6, attached: [], coatCm2: [300, 300], pieces: [], ...more,
});
const cut = (name: string, widthMm: number, heightMm: number, thicknessMm: number, count = 1): PieceSummary =>
  ({ name, widthMm, heightMm, thicknessMm, count, round: false, note: null, outline: [[0, 0], [widthMm, 0], [widthMm, heightMm], [0, heightMm]] });
const steps = (id: string, more: Partial<Making> = {}, extra = {}) => {
  const { objects, clay, firing } = project(id);
  return stepsOf({ object: objects[0], making: making(more), clay, firing, rows: null, cautions: [], ...extra });
};

test("판 기물은 밀고 자르고 세운 뒤 굽, 문양, 건조, 가마 순으로 간다", () => {
  const made = steps("plate", { pieces: [cut("바닥", 200, 150, 6), cut("벽", 300, 40, 5, 2)] });
  assert.deepEqual(made.map(({ key }) => key), ["prepare", "roll", "cut", "walls", "texture", "feet", "dry", "bisque", "glaze1", "fire"]);
  // 이름이 겹치면 끝낸 표시가 함께 켜진다.
  assert.equal(new Set(made.map(({ key }) => key)).size, made.length);
  for (const { scene, title } of made) assert.ok(scene.length > 0 && new Set(scene.map(({ id }) => id)).size === scene.length, title);
  // 말리기 전까지는 성형 크기, 다 구우면 완성 크기다.
  const scale = (key: string) => made.find((step) => step.key === key)!.scene[0].scale!;
  assert.ok(scale("walls") > scale("dry") && scale("dry") > scale("fire"));
  assert.equal(scale("fire"), 1);
});

test("조각은 두께마다 한 판에 겹치지 않게 놓인다", () => {
  const slabs = slabsFor([cut("바닥", 200, 150, 6), cut("벽", 300, 40, 5, 2), cut("옆", 80, 40, 5, 3)]);
  assert.deepEqual(slabs.map(({ thicknessMm, spots }) => [thicknessMm, spots.length]), [[6, 1], [5, 5]]);
  for (const { spots, widthMm, depthMm } of slabs) {
    spots.forEach(({ piece: a, at: [x, z] }, i) => {
      assert.ok(Math.abs(x) + a.widthMm / 2 <= widthMm / 2 && Math.abs(z) + a.heightMm / 2 <= depthMm / 2);
      for (const { piece: b, at } of spots.slice(i + 1)) {
        assert.ok(Math.abs(x - at[0]) >= (a.widthMm + b.widthMm) / 2 || Math.abs(z - at[1]) >= (a.heightMm + b.heightMm) / 2);
      }
    });
  }
});

test("코일은 몇 줄씩 빠짐없이 나누고 처지는 높이는 그 단계에서만 알린다", () => {
  const rows = Array.from({ length: 14 }, (_, i) => ({ center: [50, 10 + i * 8] as [number, number], diameterMm: 10 }));
  const groups = lifts(rows, "none");
  assert.deepEqual(groups.map(({ from, to }) => [from, to]), [[1, 5], [6, 9], [10, 14]]);
  assert.equal(groups[0].cutMm, 46);
  assert.equal(groups[2].cutMm, null);
  const droop: Caution = { kind: "droop", atMm: 60, text: "처집니다", label: "", say: "" };
  const coils = { lengthsMm: rows.map(() => 300), diametersMm: rows.map(() => 11) };
  const made = steps("coil", { inspection: { ...making().inspection, coils } }, { rows, cautions: [droop] });
  assert.deepEqual(made.filter(({ cautions }) => cautions.includes("처집니다")).map(({ key }) => key), ["lift2"]);
  assert.equal(made.flatMap((step) => step.coils?.lengthsMm ?? []).length, 14);
});

test("붙이는 차례는 굽, 물대, 손잡이, 구멍이고 앞서 붙인 것은 남아 있다", () => {
  const still = { position: [0, 0, 0], rotationQuaternion: [0, 0, 0, 1] };
  const part = (name: string, type: string) => ({ name, transform: still, generator: { type } });
  const joined = { type: "boolean", operation: "union", trimInside: true, parts: [part("몸통", "bowl"), part("손잡이", "sweep"), part("굽", "feet"), part("물대", "spout")] };
  const pierced = { type: "boolean", operation: "difference", trimInside: false, parts: [{ ...part("몸통", ""), generator: joined }, part("구멍", "cylinder")] } as unknown as Generator;
  const added = additions(pierced);
  assert.deepEqual(added.map(({ work }) => work), ["feet", "spout", "handle", "cut"]);
  assert.deepEqual(added.map(({ generator }) => (generator.type === "boolean" ? generator.parts.length : 0)), [2, 3, 4, 2]);
});

test("볼은 얇게 펼수록 넓어지고 흙의 양은 거의 같다", () => {
  const bowl = { type: "bowl", diameterMm: 120, heightMm: 60, footMm: 40, wallMm: 5 } as const;
  const [open, half] = [thickBowl(bowl, 2.4), thickBowl(bowl, 1.5)];
  assert.ok(open.diameterMm < half.diameterMm && half.diameterMm < bowl.diameterMm && open.wallMm > half.wallMm);
  assert.ok(Math.abs(open.diameterMm ** 2 * open.wallMm - 120 ** 2 * 5) < 1);
  assert.equal(upTo(bowl, 20, size).type, "boolean");
});

test("자유형은 높이에 따른 크기를 알려 주고, 아직 없는 기법은 까닭을 말한다", () => {
  const [bowl] = project("bowl").objects;
  assert.ok(bowl.generator.type === "freeform");
  const [low, high] = [spreadAt(bowl.generator, 0), spreadAt(bowl.generator, 1000)];
  assert.ok(low[0] > 0 && high[0] > low[0]);
  assert.ok(steps("bowl").some(({ key }) => key === "lift1"));
  const why = (object: SceneObject) => notYet(object);
  assert.equal(why(bowl), null);
  assert.match(why(project("mug").objects[0])!, /물레/);
  assert.match(why(project("cast").objects[0])!, /석고/);
});
