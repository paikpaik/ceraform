import type { Clay, Generator, Mold, MoldReport, MoldShape, SceneObject, Transform } from "../../bridge/model";
import type { Shown } from "../viewport/scene";

/** closed: 닫은 몰드. open: 파트를 늘어놓고 떠낸 기물을 가운데 둔 모습. form: 석고를 부을 거푸집. */
export type MoldView = "closed" | "open" | "form";

export const DEFAULT_MOLD: Mold = {
  outside: "block",
  plasterMm: 30,
  keyMm: 14,
  spareMm: 20,
  spareDeg: 10,
  basePart: false,
  draftDeg: 3,
};

const BED_KEY = "ceraform.printerBed";
/** 가정용 프린터에 흔한 크기. */
const DEFAULT_BED_MM = 220;
export const BED_RANGE = [100, 1000] as const;

/** 프린터가 한 번에 뽑을 수 있는 가로세로. 기물이 아니라 작업실의 조건이라 이 컴퓨터에 기억한다. */
export function rememberedBed(): number {
  const saved = Number(localStorage.getItem(BED_KEY));
  return saved >= BED_RANGE[0] && saved <= BED_RANGE[1] ? saved : DEFAULT_BED_MM;
}
export const rememberBed = (bedMm: number) => localStorage.setItem(BED_KEY, String(bedMm));

/** 나눈 조각을 벌려 놓는 비율. */
const APART = 1.12;

/** 몰드로 뜨는 몸통. 손잡이, 물대, 구멍은 빠진다. */
export const bodyOf = (generator: Generator): Generator =>
  generator.type === "boolean" ? bodyOf(generator.parts[0].generator) : generator;

const ROUND: Generator["type"][] = ["wheel", "bowl", "cylinder", "coil"];
export function canMold(generator: Generator) {
  const body = bodyOf(generator);
  return ROUND.includes(body.type) && !(body.type === "coil" && body.plan);
}

export const formingScale = ({ dryingRate, firingRate }: Clay) => 1 / ((1 - dryingRate) * (1 - firingRate));

const at = (x: number, y: number, rotationQuaternion: Transform["rotationQuaternion"] = [0, 0, 0, 1], z = 0): Transform => ({
  position: [x, y, z],
  rotationQuaternion,
});
/** Y축 둘레로 반 바퀴. 앞쪽 파트의 안쪽이 보이게 돌린다. */
const TURNED: Transform["rotationQuaternion"] = [0, 1, 0, 0];

/** 기물 대신 화면에 놓을 석고 파트와 떠낸 기물. */
export function moldScene(object: SceneObject, mold: Mold, report: MoldReport, clay: Clay, view: MoldView, bedMm: number): Shown[] {
  const { halfWidthMm, floorMm, hasBase } = report.section;
  const open = view === "open";
  const aside = open ? halfWidthMm * 2.25 : 0;
  const drop = open && hasBase ? -floorMm : 0;
  const piece = (shape: MoldShape, transform: Transform): Shown => ({
    ...object,
    id: Object.values(shape).join("/"),
    transform,
    coats: [],
    textures: [],
    touch: null,
    piece: { mold, clay, shape },
  });
  if (view === "form") {
    // 앞줄은 바닥, 뒷줄은 앞뒤 파트를 만드는 판과 틀. 나눈 조각은 제자리에서 조금씩 벌려 놓는다.
    const { forms } = report;
    const room = (side: "width" | "depth", indices: number[]) =>
      Math.max(...indices.map((i) => forms[i].size[side] * (forms[i].prints.length > 1 ? APART : 1)));
    const gap = room("width", [0, 1, 2]) * 0.12;
    const across = Math.max(room("width", [0, 1, 2]), hasBase ? room("width", [3, 4]) : 0) + gap;
    const place = (index: number, x: number, z: number) =>
      forms[index].prints.map(({ at: [dx, dz] }, print) =>
        piece({ kind: "form", index, print, bedMm }, at(x + dx * APART, 0, undefined, z + dz * APART)),
      );
    const back = [...place(0, -across, 0), ...place(2, 0, 0), ...place(1, across, 0)];
    if (!hasBase) return back;
    const front = (room("depth", [0, 1, 2]) + room("depth", [3, 4])) / 2 + gap;
    return [...back, ...place(3, -across / 2, front), ...place(4, across / 2, front)];
  }
  const plaster = (index: number, transform: Transform) => piece({ kind: "plaster", index }, transform);
  const parts = [plaster(0, at(-aside, drop, open ? TURNED : undefined)), plaster(1, at(aside, drop))];
  if (hasBase) parts.push(plaster(2, at(0, 0)));
  if (open) {
    parts.push({
      ...object,
      id: "mold/cast",
      generator: bodyOf(object.generator),
      transform: at(0, hasBase ? floorMm : 0),
      coats: [],
      textures: [],
      touch: null,
      scale: formingScale(clay),
    });
  }
  return parts;
}
