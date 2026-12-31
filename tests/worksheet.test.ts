import assert from "node:assert/strict";
import { test } from "node:test";
import type { Attached, Clay, Coat, Firing, Glaze, Making, SceneObject, SheetBlock, SheetTopic } from "../src/bridge/model";
import { dryOn } from "../src/features/glaze/fired";
import { GLAZES } from "../src/features/glaze/glazes";
import { isMixed } from "../src/features/glaze/fired";
import { attachedText, clayNeed, dryOf, glazesIn, gravityOf, needOf, sheetOf, usualBatch, weightText, type Job, type Order } from "../src/features/worksheet/worksheet";

const clay: Clay = { presetId: null, name: "백자토", dryingRate: 0.05, firingRate: 0.07, densityGPerCm3: 1.8, firedColor: "#eeeeee", expansion: 6.6, source: "measured" };
const firing: Firing = { name: "큰 가마", peakC: 1250, atmosphere: "reduction", holdMinutes: 30, cooling: "normal" } as Firing;
const mixed = GLAZES.find(isMixed)!;
const coat = (glaze: Glaze, patch: Partial<Coat> = {}): Coat => ({
  glaze, area: "all", fromMm: 3, toMm: null, dripMm: 0, underside: false, levelInside: false, layer: { type: "measured", thicknessMm: 1 }, ...patch,
});
const size = { width: 90, depth: 90, height: 100 };

function job(coats: Coat[], patch: Partial<Making> = {}): Job {
  const object = { id: "a", name: "컵", generator: { type: "cylinder", diameterMm: 80, heightMm: 90, wallMm: 4 }, coats, firing: null, mold: null, textures: [], touch: null } as unknown as SceneObject;
  const making = {
    inspection: { finished: size, forming: size, clayMassG: 400, clayVolumeCm3: 222, capacityMl: 300, coils: null, trappedVoids: 0 },
    wallMm: [4.5, 4.5], floorMm: 4.5, attached: [], coatCm2: coats.map(() => 100), pieces: [], ...patch,
  } as unknown as Making;
  return { object, making, mold: null };
}
const order: Order = { count: 1, sparePercent: 0, batchesG: [1000] };
const shop = { clay, firing, author: "작가", project: "작품", date: "2026-12-31" };
const write = (one: Job, plan = order) => sheetOf(one, plan, glazesIn([one.object]), shop, null);
const factsOf = (topic: SheetTopic) => topic.blocks.flatMap((block) => (block.type === "facts" ? block.rows : []));
const valueOf = (topic: SheetTopic, label: string) => factsOf(topic).find((fact) => fact.label === label)?.value;
const tables = (topic: SheetTopic) => topic.blocks.filter((block): block is Extract<SheetBlock, { type: "table" }> => block.type === "table");

test("개수와 여유만큼 흙을 셈한다", () => {
  const plan = { ...order, count: 5, sparePercent: 10 };
  const topic = write(job([]), plan).columns[0].find(({ title }) => title === "흙")!;
  assert.equal(valueOf(topic, "한 개"), "400 g");
  assert.equal(valueOf(topic, "5개"), "2.00 kg");
  assert.equal(valueOf(topic, "준비할 흙"), "2.20 kg (10% 넉넉히)");
  assert.ok(Math.abs(clayNeed([job([])], plan) - 2200) < 1e-9);
  assert.equal(valueOf(topic, "수축률"), "11.7% (건조 5% · 소성 7%)");
});

test("같은 유약을 여러 번 입혀도 배합은 한 번 적고 양은 더한다", () => {
  const twice = job([coat(mixed), coat(mixed, { fromMm: 50 })]);
  const topic = write(twice).columns[1].find(({ title }) => title === "유약")!;
  assert.equal(tables(topic).length, 1);
  assert.ok(Math.abs(needOf(mixed, [twice]) - 2 * dryOn(100, 1)) < 1e-9);
  assert.equal(glazesIn([twice.object]).length, 1);
});

test("계량한 무게의 합이 정한 양과 맞는다", () => {
  const topic = write(job([coat(mixed)]), { ...order, batchesG: [2000] }).columns[1][0];
  const [table] = tables(topic);
  const base = table.rows.filter(([name]) => !name.startsWith("+")).reduce((sum, row) => sum + Number(row[2]), 0);
  assert.ok(Math.abs(base - 2000) < 2, String(base));
});

test("유약 높이는 초벌 기물에서 잰 값으로 적는다", () => {
  const topic = write(job([coat(mixed, { fromMm: 10, toMm: 60, area: "outside" })])).columns[1][0];
  assert.equal(valueOf(topic, "높이"), "바닥에서 11–65 mm");
  assert.equal(valueOf(topic, "입힐 곳"), "겉");
  const all = write(job([coat(mixed, { fromMm: 10 })])).columns[1][0];
  assert.equal(valueOf(all, "높이"), "바닥에서 11 mm 위부터, 안쪽은 바닥까지");
});

test("담그지 않고 두께만 정한 유약에는 물의 양을 적지 않는다", () => {
  assert.equal(gravityOf(mixed, [job([coat(mixed)]).object]), null);
  const dipped = job([coat(mixed, { layer: { type: "dip", specificGravity: 1.45, seconds: 3, times: 1 } })]);
  assert.equal(gravityOf(mixed, [dipped.object]), 1.45);
  assert.equal(valueOf(write(job([coat(mixed)])).columns[1][0], "물"), undefined);
  assert.match(valueOf(write(dipped).columns[1][0], "물")!, /유약물/);
});

test("따로 굽는 기물은 그 소성을 적는다", () => {
  const own = job([]);
  own.object = { ...own.object, firing: { ...firing, name: "작은 가마", peakC: 1220 } };
  const topic = write(own).rest[0];
  assert.equal(valueOf(topic, "가마"), "작은 가마");
  assert.match(valueOf(topic, "최고 온도")!, /^1220/);
});

test("갤 양은 드는 양보다 넉넉하게 시작한다", () => {
  assert.equal(usualBatch(mixed, 100), 1000);
  const batch = usualBatch(mixed, 3000);
  assert.ok(batch % 100 === 0 && dryOf(mixed, batch) >= 3600);
});

test("붙이는 것의 치수를 만드는 말로 적는다", () => {
  const handle: Attached = { name: "손잡이", count: 1, type: "handle", lengthMm: 121.4, startMm: [15, 9], endMm: [12, 7], atMm: [24.6, 79.2] };
  assert.equal(attachedText(handle), "길이 121 mm\n폭 × 두께 15.0 × 9.0 → 12.0 × 7.0 mm\n붙는 높이 25, 79 mm");
  assert.equal(weightText(9.44), "9.4 g");
});
