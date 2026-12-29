import type { Clay, Generator, Mold, MoldKind, MoldReport, SceneObject, Transform } from "../../bridge/model";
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

/** 몰드로 뜨는 몸통. 손잡이, 물대, 구멍은 빠진다. */
export const bodyOf = (generator: Generator): Generator =>
  generator.type === "boolean" ? bodyOf(generator.parts[0].generator) : generator;

const ROUND: Generator["type"][] = ["wheel", "bowl", "cylinder", "coil"];
export const canMold = (generator: Generator) => ROUND.includes(bodyOf(generator).type);

export const formingScale = ({ dryingRate, firingRate }: Clay) => 1 / ((1 - dryingRate) * (1 - firingRate));

const at = (x: number, y: number, rotationQuaternion: Transform["rotationQuaternion"] = [0, 0, 0, 1], z = 0): Transform => ({
  position: [x, y, z],
  rotationQuaternion,
});
/** Y축 둘레로 반 바퀴. 앞쪽 파트의 안쪽이 보이게 돌린다. */
const TURNED: Transform["rotationQuaternion"] = [0, 1, 0, 0];

/** 기물 대신 화면에 놓을 석고 파트와 떠낸 기물. */
export function moldScene(object: SceneObject, mold: Mold, report: MoldReport, clay: Clay, view: MoldView): Shown[] {
  const { halfWidthMm, floorMm, hasBase } = report.section;
  const open = view === "open";
  const aside = open ? halfWidthMm * 2.25 : 0;
  const drop = open && hasBase ? -floorMm : 0;
  const piece = (index: number, transform: Transform, kind: MoldKind = "plaster"): Shown => ({
    ...object,
    id: `${kind}/${index}`,
    transform,
    coats: [],
    piece: { mold, clay, kind, index },
  });
  if (view === "form") {
    // 앞줄은 바닥, 뒷줄은 앞뒤 파트를 만드는 판과 틀
    const [side] = report.forms;
    const across = side.size.width * 1.12;
    const back = [piece(0, at(-across, 0), "form"), piece(2, at(0, 0), "form"), piece(1, at(across, 0), "form")];
    if (!hasBase) return back;
    const front = (side.size.depth + report.forms[3].size.depth) / 2 + side.size.width * 0.12;
    return [
      ...back,
      piece(3, at(-across / 2, 0, undefined, front), "form"),
      piece(4, at(across / 2, 0, undefined, front), "form"),
    ];
  }
  const parts = [piece(0, at(-aside, drop, open ? TURNED : undefined)), piece(1, at(aside, drop))];
  if (hasBase) parts.push(piece(2, at(0, 0)));
  if (open) {
    parts.push({
      ...object,
      id: "mold/cast",
      generator: bodyOf(object.generator),
      transform: at(0, hasBase ? floorMm : 0),
      coats: [],
      scale: formingScale(clay),
    });
  }
  return parts;
}
