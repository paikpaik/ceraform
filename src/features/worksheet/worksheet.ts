import type {
  Attached, Clay, Coat, Fact, Firing, Generator, Glaze, Layer, Making, MixedGlaze, MoldReport, PieceSummary, Point, SceneObject, Sheet,
  SheetBlock, SheetTopic, Size,
} from "../../bridge/model";
import { gramsText, sameRecipe, totalOf } from "../glaze/chemistry";
import { baume, dryOn, fire, flowOf, isMixed, rawThickness, reachesFloor, slurryLiters, waterFor } from "../glaze/fired";
import { coneOf, COOLINGS, firingText } from "../glaze/firing";
import { foundation, isVessel } from "../objects/presets";
import { textureName } from "../texture/texture";

/** 지시서를 쓰는 데 필요한, 기물 하나의 값. */
export interface Job {
  object: SceneObject;
  making: Making;
  /** 석고 몰드로 떠내는 기물일 때만 있다. */
  mold: MoldReport | null;
}

export interface Order {
  count: number;
  /** 흙을 넉넉히 준비하는 비율(%). */
  sparePercent: number;
  /** 유약마다 갤 양: 기본 배합의 마른 무게. `glazesIn`의 순서와 같다. */
  batchesG: number[];
}

const USUAL_BATCH_G = 1000;

/** 따로 정하지 않았을 때 갤 양. 드는 양보다 넉넉한 100g 단위의 기본 배합 무게. */
export function usualBatch(glaze: MixedGlaze, needG: number): number {
  const base = (needG * 1.2) / dryOf(glaze, 1);
  return Math.max(USUAL_BATCH_G, Math.ceil(base / 100) * 100);
}

export const mm = (value: number) => value.toFixed(1);
/** 1kg부터는 kg으로 적는다. */
export const weightText = (g: number) => (g >= 1000 ? `${(g / 1000).toFixed(2)} kg` : g >= 10 ? `${Math.round(g)} g` : `${g.toFixed(1)} g`);
export const litersText = (liters: number) => (liters >= 1 ? `${liters.toFixed(1)} L` : `${Math.round(liters * 1000)} ml`);

export const sizeText = ({ width, depth, height }: Size) => `${mm(width)} × ${mm(depth)} × ${mm(height)} mm`;
export const rangeText = ([low, high]: Point) => (mm(low) === mm(high) ? mm(low) : `${mm(low)}–${mm(high)}`);

const sameMix = (a: Glaze, b: Glaze) => a.name === b.name && isMixed(a) && isMixed(b) && sameRecipe(a.recipe, b.recipe);

/** 배합이 있는 유약을 한 번씩만. */
export function glazesIn(objects: SceneObject[]): MixedGlaze[] {
  const found: MixedGlaze[] = [];
  for (const { glaze } of objects.flatMap((object) => object.coats)) {
    if (isMixed(glaze) && !found.some((one) => sameMix(one, glaze))) found.push(glaze);
  }
  return found;
}

/** 이 유약을 입히는 데 드는 마른 유약(g). 한 벌씩 만들 때의 양이다. */
export const needOf = (glaze: Glaze, jobs: Job[]) =>
  jobs
    .flatMap(({ object, making }) => object.coats.map((coat, i) => (sameMix(coat.glaze, glaze) ? dryOn(making.coatCm2[i], rawThickness(coat.layer)) : 0)))
    .reduce((a, b) => a + b, 0);

/** 첨가까지 더한 마른 유약(g). */
export const dryOf = ({ recipe }: MixedGlaze, batchG: number) => batchG * (1 + totalOf(recipe.additions) / 100);

/** 이 유약을 처음 입히는 농도. 두께만 정했으면 null. */
export function gravityOf(glaze: Glaze, objects: SceneObject[]): number | null {
  const layers = objects.flatMap(({ coats }) => coats.filter((coat) => sameMix(coat.glaze, glaze)).map((coat) => coat.layer));
  const dipped = layers.find((layer): layer is Extract<Layer, { type: "dip" }> => layer.type === "dip");
  return dipped?.specificGravity ?? null;
}

/** 준비할 젖은 흙(g). 몰드로 떠내는 기물은 흙물을 쓰므로 세지 않는다. */
export const clayNeed = (jobs: Job[], { count, sparePercent }: Order) =>
  jobs.reduce((sum, { making, mold }) => sum + (mold ? 0 : making.inspection.clayMassG), 0) * count * (1 + sparePercent / 100);

const METHODS: Partial<Record<Generator["type"], string>> = {
  wheel: "물레",
  coil: "코일 쌓기",
  tray: "판 작업",
  box: "판 작업",
  cylinder: "판 작업",
  extrusion: "판 작업",
  bowl: "핀칭",
};

function sizes({ making, mold }: Job, clay: Clay): SheetTopic {
  const { inspection, wallMm, floorMm } = making;
  const k = 1 / (1 - shrinkage(clay));
  const thick = (value: Point) => `${rangeText(value)} mm (구운 뒤 ${rangeText([value[0] / k, value[1] / k])})`;
  const rows: Fact[] = [
    { label: "빚을 크기", value: sizeText(inspection.forming), strong: true },
    { label: "구운 크기", value: sizeText(inspection.finished) },
  ];
  if (wallMm && !mold) rows.push({ label: "벽 두께", value: thick(wallMm) });
  if (floorMm !== null && !mold) rows.push({ label: wallMm || inspection.coils ? "바닥 두께" : "판 두께", value: thick([floorMm, floorMm]) });
  if (inspection.capacityMl !== null) rows.push({ label: "용량", value: `${Math.round(inspection.capacityMl)} ml (가득 채워)` });
  const blocks: SheetBlock[] = [{ type: "facts", rows }];
  if (inspection.trappedVoids > 0) blocks.push({ type: "note", text: `막힌 빈 공간이 ${inspection.trappedVoids}곳 있습니다. 굽기 전에 공기구멍을 뚫습니다.` });
  return { title: "치수", note: "너비 × 깊이 × 높이", blocks };
}

const shrinkage = ({ dryingRate, firingRate }: Clay) => 1 - (1 - dryingRate) * (1 - firingRate);
const percent = (rate: number) => `${Math.round(rate * 1000) / 10}%`;

function clayTopic({ making, mold }: Job, clay: Clay, { count, sparePercent }: Order): SheetTopic {
  const rows: Fact[] = [
    { label: "점토", value: clay.name },
    { label: "수축률", value: `${percent(shrinkage(clay))} (건조 ${percent(clay.dryingRate)} · 소성 ${percent(clay.firingRate)})` },
  ];
  if (mold) {
    rows.push({ label: "흙물", value: `한 번 붓는 데 ${litersText(mold.slipMl / 1000)}`, strong: true });
  } else {
    const one = making.inspection.clayMassG;
    rows.push({ label: "한 개", value: weightText(one), strong: count === 1 && !sparePercent });
    if (count > 1) rows.push({ label: `${count}개`, value: weightText(one * count), strong: !sparePercent });
    if (sparePercent) rows.push({ label: "준비할 흙", value: `${weightText(one * count * (1 + sparePercent / 100))} (${sparePercent}% 넉넉히)`, strong: true });
  }
  return { title: "흙", note: mold ? "" : "젖은 흙의 무게", blocks: [{ type: "facts", rows }] };
}

const LEGS = { round: "기둥", slab: "판", ball: "공" } as const;
const pair = ([a, b]: Point) => `${mm(a)} × ${mm(b)}`;

/** 붙이는 것 하나를 만들 치수. */
export function attachedText(one: Attached): string {
  switch (one.type) {
    case "handle": {
      const tapered = pair(one.startMm) !== pair(one.endMm);
      const [low, high] = one.atMm.map(Math.round);
      return [
        `길이 ${Math.round(one.lengthMm)} mm`,
        `폭 × 두께 ${pair(one.startMm)}${tapered ? ` → ${pair(one.endMm)}` : ""} mm`,
        `붙는 높이 ${low === high ? low : `${low}, ${high}`} mm`,
      ].join("\n");
    }
    case "spout":
      return `길이 ${Math.round(one.lengthMm)} mm · 두께 ${mm(one.wallMm)} mm\n지름 ${mm(one.baseMm)} → ${mm(one.tipMm)} mm\n붙는 높이 ${Math.round(one.atMm)} mm`;
    case "ring":
      return `폭 ${mm(one.widthMm)} × 높이 ${mm(one.heightMm)} mm`;
    case "legs": {
      const taper = one.shape !== "ball" && mm(one.widthMm) !== mm(one.tipMm) ? ` → ${mm(one.tipMm)}` : "";
      const thick = one.shape === "slab" ? ` · 두께 ${mm(one.thicknessMm)}` : "";
      return `${LEGS[one.shape]} ${one.legs}개 · ${one.shape === "slab" ? "폭" : "지름"} ${mm(one.widthMm)}${taper}${thick} · 높이 ${mm(one.heightMm)} mm`;
    }
    case "hole":
      return `지름 ${mm(one.diameterMm)} mm`;
    case "other":
      return `${one.cut ? "깎아 냄 · " : ""}${sizeText(one.size)}`;
  }
}

function pieceTable(pieces: PieceSummary[]): SheetBlock[] {
  const rows = pieces.map((piece) => [
    piece.name,
    String(piece.count),
    piece.round ? `지름 ${mm(piece.widthMm)}` : `${mm(piece.widthMm)} × ${mm(piece.heightMm)}`,
    mm(piece.thicknessMm),
  ]);
  const notes = [...new Set(pieces.flatMap(({ note }) => note ?? []))];
  return [
    { type: "table", head: ["재단할 조각", "장", "크기 (mm)", "두께"], rows },
    ...notes.map((text): SheetBlock => ({ type: "note", text })),
  ];
}

function shaping({ object, making, mold }: Job, { count }: Order): SheetTopic | null {
  const rows: Fact[] = [];
  const blocks: SheetBlock[] = [];
  const method = METHODS[foundation(object.generator).type];
  if (mold) {
    rows.push({ label: "방법", value: `석고 몰드 ${mold.parts.length}조각` });
    if (mold.wallMm !== null) rows.push({ label: "붙일 두께", value: `${mm(mold.wallMm)} mm가 되면 흙물을 따라 냅니다` });
    rows.push({ label: "석고", value: `${(mold.plasterCm3 / 1000).toFixed(2)} L` });
  } else if (method) rows.push({ label: "방법", value: method });
  const { coils } = making.inspection;
  if (coils && !mold) {
    const { diametersMm, lengthsMm } = coils;
    const thick: Point = [Math.min(...diametersMm), Math.max(...diametersMm)];
    const varied = mm(thick[0]) !== mm(thick[1]);
    rows.push({ label: "코일", value: `지름 ${rangeText(thick)} mm · ${lengthsMm.length}줄 · 모두 ${(lengthsMm.reduce((a, b) => a + b, 0) / 1000).toFixed(2)} m`, strong: true });
    blocks.push(
      { type: "note", text: `아래부터 한 줄의 길이${varied ? "와 지름" : ""} (mm)` },
      {
        type: "list",
        columns: varied ? 3 : 4,
        items: lengthsMm.map((length, i) => `${i + 1}. ${Math.round(length)}${varied ? ` · ${mm(diametersMm[i])}` : ""}`),
      },
    );
  }
  if (making.pieces.length && !mold) blocks.push(...pieceTable(making.pieces));
  const added: Fact[] = making.attached.map((one) => ({ label: one.count > 1 ? `${one.name} ×${one.count}` : one.name, value: attachedText(one) }));
  if (object.textures.length) added.push({ label: "문양", value: object.textures.map(textureName).join(", ") });
  if (!rows.length && !blocks.length && !added.length) return null;
  const facts = (list: Fact[]): SheetBlock[] => (list.length ? [{ type: "facts", rows: list }] : []);
  return { title: "성형", note: count > 1 ? "한 개를 만드는 치수" : "", blocks: [...facts(rows), ...blocks, ...facts(added)] };
}

const PLACES = { all: "안팎", outside: "겉", inside: "안" } as const;

/** 초벌 기물에서 잰 유약의 높이. */
function heightText(coat: Coat, object: SceneObject, clay: Clay): string {
  const at = (value: number) => String(Math.round(value / (1 - clay.firingRate)));
  const levelled = coat.area !== "inside" || coat.levelInside;
  const from = levelled && coat.fromMm > 0 ? at(coat.fromMm) : null;
  const to = coat.toMm === null ? null : at(coat.toMm);
  const text =
    from && to ? `바닥에서 ${from}–${to} mm` : from ? `바닥에서 ${from} mm 위부터` : to ? `바닥부터 ${to} mm까지` : "끝까지";
  const deep = from && coat.area === "all" && !coat.levelInside && isVessel(object.generator);
  return deep ? `${text}, 안쪽은 바닥까지` : text;
}

/** 유약 한 겹을 어디에 얼마나 입히는지. */
export function coatFacts(coat: Coat, object: SceneObject, clay: Clay): Fact[] {
  const { glaze, layer } = coat;
  const rows: Fact[] = [
    { label: "입힐 곳", value: PLACES[coat.area] + (coat.underside && coat.area !== "inside" ? "과 굽 안쪽" : "") },
    { label: "높이", value: heightText(coat, object, clay) },
  ];
  if (!isMixed(glaze)) return rows;
  if (layer.type === "dip") {
    const { specificGravity, seconds, times } = layer;
    rows.push({ label: "담그기", value: `비중 ${specificGravity.toFixed(2)} (보메 ${baume(specificGravity).toFixed(0)}°) · ${seconds}초${times > 1 ? ` · ${times}번` : ""}`, strong: true });
  }
  rows.push({ label: "마른 두께", value: `${layer.type === "dip" ? "약 " : ""}${rawThickness(layer).toFixed(2)} mm`, strong: layer.type !== "dip" });
  return rows;
}

/** 구우며 바닥까지 흘러내릴 것 같으면 그 안내. */
export function flowNote(coat: Coat, firing: Firing, clay: Clay): string | null {
  if (!isMixed(coat.glaze)) return null;
  const fired = fire(coat.glaze, firing, clay);
  if (!reachesFloor(coat, fired)) return null;
  return `구우면 약 ${flowOf(fired, rawThickness(coat.layer)).toFixed(0)} mm 흘러 판에 붙을 수 있습니다. 받침을 댑니다.`;
}

function recipeBlocks(glaze: MixedGlaze, batchG: number, gravity: number | null): SheetBlock[] {
  const { base, additions } = glaze.recipe;
  const total = totalOf(base) || 1;
  const share = (value: number) => String(Math.round(value * 100) / 100);
  const dryG = dryOf(glaze, batchG);
  const blocks: SheetBlock[] = [
    {
      type: "table",
      head: ["원료", "%", "g"],
      rows: [
        ...base.map(({ material, amount }) => [material.name, share((amount / total) * 100), gramsText((amount / total) * batchG)]),
        ...additions.map(({ material, amount }) => [`+ ${material.name}`, share(amount), gramsText((amount / 100) * batchG)]),
      ],
      foot: ["마른 유약", "", gramsText(dryG)],
      check: true,
    },
  ];
  if (gravity !== null) {
    blocks.push({ type: "facts", rows: [{ label: "물", value: `약 ${weightText(waterFor(dryG, gravity))} → 유약물 약 ${litersText(slurryLiters(dryG, gravity))}` }] });
  }
  return blocks;
}

function glazing({ object, making }: Job, clay: Clay, firing: Firing, order: Order, glazes: MixedGlaze[]): SheetTopic | null {
  if (!object.coats.length) return null;
  const listed = new Set<number>();
  const blocks = object.coats.flatMap((coat, i): SheetBlock[] => {
    const { glaze, layer } = coat;
    const rows = coatFacts(coat, object, clay);
    const heading: SheetBlock = { type: "heading", text: object.coats.length > 1 ? `${i + 1}. ${glaze.name}` : glaze.name };
    if (!isMixed(glaze)) return [heading, { type: "facts", rows }, { type: "note", text: "배합 없이 색만 정한 유약이라 농도와 양은 셈하지 않습니다." }];
    const raw = rawThickness(layer);
    const one = dryOn(making.coatCm2[i], raw);
    rows.push({ label: "묻는 양", value: `마른 유약 약 ${weightText(one)}${order.count > 1 ? ` · ${order.count}개 ${weightText(one * order.count)}` : ""}` });
    const result: SheetBlock[] = [heading, { type: "facts", rows }];
    const flow = flowNote(coat, firing, clay);
    if (flow) result.push({ type: "note", text: flow });
    const at = glazes.findIndex((other) => sameMix(other, glaze));
    // 같은 유약을 두 번 입혀도 배합은 한 번만 적는다.
    if (!listed.has(at)) result.push(...recipeBlocks(glaze, order.batchesG[at], layer.type === "dip" ? layer.specificGravity : null));
    listed.add(at);
    return result;
  });
  return { title: "유약", note: "높이는 초벌 기물에서 잰 값", blocks };
}

export function firingFacts(firing: Firing): Fact[] {
  const plan = firingText(firing);
  const cooling = COOLINGS.find(({ value }) => value === firing.cooling)!.label;
  const rows: Fact[] = [
    { label: "최고 온도", value: plan, strong: true },
    { label: "유지", value: firing.holdMinutes > 0 ? `${firing.holdMinutes}분` : "없음" },
    { label: "식히기", value: cooling },
    { label: "콘", value: coneOf(firing) },
  ];
  if (firing.name !== plan) rows.unshift({ label: "가마", value: firing.name });
  return rows;
}

export interface Workshop {
  clay: Clay;
  firing: Firing;
  author: string;
  project: string;
  date: string;
}

/** `glazes`는 함께 적는 모든 기물의 `glazesIn`이다. */
export function sheetOf(job: Job, order: Order, glazes: MixedGlaze[], { clay, firing, author, project, date }: Workshop, picture: string | null): Sheet {
  const { object } = job;
  const kiln = object.firing ?? firing;
  const kept = (list: (SheetTopic | null)[]) => list.filter((topic) => topic !== null);
  return {
    title: object.name,
    about: [author, date, `${order.count}개`, project === object.name ? "" : project].filter(Boolean),
    picture,
    columns: [
      kept([sizes(job, clay), clayTopic(job, clay, order), shaping(job, order)]),
      kept([glazing(job, clay, kiln, order, glazes)]),
    ],
    rest: [{ title: "소성", blocks: [{ type: "facts", rows: firingFacts(kiln) }] }],
  };
}
