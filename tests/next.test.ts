import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Inspection, Project, SceneObject, ShapeCheck } from "../src/bridge/model";
import { nextSteps, subjectOf } from "../src/features/chat/next";
import { inspectionCautions, isThin, shapeCautions } from "../src/features/inspector/cautions";

const example = (id: string) => (JSON.parse(readFileSync(`src-tauri/examples/${id}.ceramic`, "utf8")) as Project).objects;
const labels = (object: SceneObject, among = [object]) => nextSteps(object, among, []).steps.map(({ label }) => label);
const bare = (change: Partial<SceneObject> = {}) =>
  ({
    id: "a",
    name: "원통",
    generator: { type: "cylinder", diameterMm: 80, heightMm: 90, wallMm: 4 },
    transform: { position: [0, 0, 0], rotationQuaternion: [0, 0, 0, 1] },
    coats: [],
    firing: null,
    mold: null,
    textures: [],
    touch: null,
    ...change,
  }) as SceneObject;

test("남은 일을 만드는 순서대로 셋까지 권한다", () => {
  assert.deepEqual(labels(bare()), ["굽이나 다리 붙이기", "표면에 문양 넣기", "유약 입히기"]);
  assert.deepEqual(labels(bare({ coats: example("mug")[0].coats })), ["굽이나 다리 붙이기", "표면에 문양 넣기", "작업 지시서 만들기"]);
  // 다 만든 예제는 지시서만 남거나, 적어도 지시서로 갈 수 있다.
  for (const id of ["mug", "bowl", "coil"]) assert.ok(labels(example(id)[0]).includes("작업 지시서 만들기"), id);
});

test("떨어져 있는 손잡이는 먼저 붙이게 한다", () => {
  const handle = bare({ id: "b", name: "손잡이", generator: { type: "sweep" } as SceneObject["generator"] });
  assert.deepEqual(labels(handle, [bare(), handle]), ["원통에 붙이기"]);
});

test("무엇을 말하는지 또렷할 때만 권한다", () => {
  const [a, b] = [bare(), bare({ id: "b" })];
  assert.equal(subjectOf([a], []), a);
  assert.equal(subjectOf([a, b], []), null);
  assert.equal(subjectOf([a, b], ["b"]), b);
  assert.equal(subjectOf([a, b], ["a", "b"]), null);
  assert.equal(subjectOf([], []), null);
});

test("유의사항은 문제가 있을 때만, 한 번에 둘까지 보인다", () => {
  const fine = { trappedVoids: 0, spillsAtMm: null, tipsAtDeg: 30 } as Inspection;
  assert.deepEqual(inspectionCautions(fine), []);
  const bad = inspectionCautions({ ...fine, trappedVoids: 2, spillsAtMm: 40, tipsAtDeg: 0.4 });
  assert.equal(bad.length, 3);
  assert.match(bad[2].text, /서지 못합니다/);
  assert.equal(nextSteps(bare(), [bare()], bad).cautions.length, 2);

  const wall: ShapeCheck = { thinnestMm: 3, thinnestHeightMm: 10, selfIntersecting: false, stand: { thickestMm: 6, thickestHeightMm: 5, thinnestMm: 3, droop: null } };
  assert.deepEqual(shapeCautions(wall), []);
  assert.equal(shapeCautions({ ...wall, selfIntersecting: true, stand: { ...wall.stand!, thickestMm: 12 } }).length, 2);
  assert.ok(isThin(wall, 4) && !isThin(wall, 3));
});
