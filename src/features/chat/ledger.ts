import type { DocumentView, Edit, Generator, Project, SceneObject } from "../../bridge/model";
import { textureName } from "../texture/texture";
import { wheelSize } from "./shapes";
import { hasCoils, touchText } from "../touch/touch";

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/**
 * Claude가 알고 있는 프로젝트의 모습.
 *
 * 사용자는 대화하는 틈틈이 직접 고친다. 무엇이 달라졌는지 알려 주고, 옛 모습을 보고 정한 편집은 막는 데 쓴다.
 */
export class Ledger {
  private known: Project | null = null;
  /** 어느 대화가 아는 모습인지. 앱 밖의 Claude에서 온 요청이 끼어들면 없다. */
  private talk: string | null = null;
  /** 이번 답에서 한 편집. 사용자의 편집이 끼어들면 한 번에 되돌릴 수 없다. */
  private turn = { active: false, project: "", revision: 0, steps: 0, mixed: false };

  /** 다른 프로젝트를 열었으면 아는 것이 없다. */
  before({ project }: DocumentView): Project | null {
    return this.known?.projectId === project.projectId ? this.known : null;
  }

  learn({ project }: DocumentView) {
    this.known = project;
    if (!this.turn.active) this.talk = null;
  }

  /** 앱 안의 대화에서 말을 보낸다. 이 대화가 마지막으로 본 모습을 돌려준다. 모르면 null. */
  begin(doc: DocumentView, talk: string, fresh: boolean): Project | null {
    const known = !fresh && this.talk === talk ? this.before(doc) : null;
    this.turn = { active: true, project: doc.project.projectId, revision: doc.revision, steps: 0, mixed: false };
    this.talk = talk;
    this.learn(doc);
    return known;
  }

  /** 답하는 사이에 다른 프로젝트를 열었으면 그것을 고치면 안 된다. */
  strayed({ project }: DocumentView) {
    return this.turn.active && this.turn.project !== project.projectId;
  }

  /** Claude의 편집으로 달라진 것만 안다고 적는다. 그 밖에 사용자가 바꾼 것은 모르는 채로 남는다. */
  wrote(from: DocumentView, to: DocumentView) {
    this.turn.mixed ||= from.revision !== this.turn.revision;
    this.turn.steps += 1;
    this.turn.revision = to.revision;
    if (!this.turn.active) this.talk = null;
    const known = this.before(from);
    if (!known) return;
    const old = new Map(from.project.objects.map((o) => [o.id, o]));
    const seen = new Map(known.objects.map((o) => [o.id, o]));
    for (const object of to.project.objects) if (!same(old.get(object.id), object)) seen.set(object.id, object);
    const left = new Set(to.project.objects.map((o) => o.id));
    for (const id of old.keys()) if (!left.has(id)) seen.delete(id);
    this.known = {
      ...known,
      name: same(from.project.name, to.project.name) ? known.name : to.project.name,
      clay: same(from.project.clay, to.project.clay) ? known.clay : to.project.clay,
      firing: same(from.project.firing, to.project.firing) ? known.firing : to.project.firing,
      objects: [...seen.values()],
    };
  }

  /** 여러 편집을 한꺼번에 되돌린 것처럼, 되돌리기로 묶을 수 없는 변화. */
  jumped(to: DocumentView) {
    this.learn(to);
    this.turn = { ...this.turn, revision: to.revision, mixed: true };
  }

  end() {
    this.turn.active = false;
    const { steps, revision, mixed } = this.turn;
    return { steps, revision, undoable: steps > 0 && !mixed };
  }

  /** 이 편집이 건드리는 것 가운데 Claude가 본 뒤로 사용자가 바꾼 것. */
  stale(doc: DocumentView, edit: Edit): { ids: string[]; clay: boolean; firing: boolean } {
    const known = this.before(doc);
    if (!known) return { ids: [], clay: false, firing: false };
    const { project } = doc;
    return {
      ids: touched(edit).filter((id) => {
        const now = project.objects.find((o) => o.id === id);
        return now !== undefined && !same(now, known.objects.find((o) => o.id === id));
      }),
      clay: edit.type === "setClay" && !same(project.clay, known.clay),
      firing: edit.type === "setFiring" && !same(project.firing, known.firing),
    };
  }
}

function touched(edit: Edit): string[] {
  switch (edit.type) {
    case "replaceObject":
      return [edit.object.id];
    case "joinObjects":
      return edit.ids;
    case "fitLid":
      return edit.lid === null ? [edit.vessel] : [edit.vessel, edit.lid];
    case "addPart":
    case "duplicateObject":
    case "deleteObject":
    case "separateObject":
    case "prepareSculpt":
    case "pierceObject":
      return [edit.id];
    default:
      return [];
  }
}

const NAMES: Record<string, string> = {
  heightMm: "높이",
  diameterMm: "지름",
  widthMm: "너비",
  depthMm: "깊이",
  thicknessMm: "두께",
  wallMm: "벽 두께",
  floorMm: "바닥 두께",
  baseMm: "바닥 두께",
  footMm: "바닥 지름",
  coilMm: "코일 굵기",
  tipMm: "끝 굵기",
  rows: "줄마다 굵기",
  rings: "고리",
  rimMm: "입구 두께",
  cornerMm: "안쪽 바닥 둥글기",
  plan: "바닥 모양",
  lipMm: "입구 둥글기",
  filletMm: "안쪽 구석 둥글기",
  edgeMm: "밑 모서리 둥글기",
  leanDeg: "벽 기울기",
  dividers: "칸막이",
  outline: "윤곽",
  path: "곡선",
  inner: "안쪽 선",
  foot: "굽",
  lip: "입술",
  smoothed: "코일 자국 다듬기",
  form: "종류와 크기",
  insetMm: "안으로 들인 거리",
  flareMm: "붙는 자리 퍼짐",
  turnDeg: "돌린 각도",
};

const mm = (value: number) => String(Math.round(value * 10) / 10);
const step = (label: string, from: number, to: number, unit = " mm") => `${label} ${mm(from)} → ${mm(to)}${unit}`;

async function shapeChanges(old: Generator, now: Generator): Promise<string[]> {
  if (same(old, now)) return [];
  if (old.type !== now.type) {
    if (now.type === "sculpted") return ["손으로 빚기 시작"];
    if (now.type === "boolean") return ["파트를 더하거나 구멍을 냄"];
    return ["모양을 새로 바꿈"];
  }
  if (now.type === "sculpted") return ["손으로 빚어 모양을 바꿈"];
  if (now.type === "boolean" && old.type === "boolean") {
    if (old.parts.length !== now.parts.length) return ["파트를 더하거나 뺌"];
    const inner = await Promise.all(
      now.parts.map(async (part, i) => {
        const before = old.parts[i];
        const changes = await shapeChanges(before.generator, part.generator);
        if (!same(before.transform, part.transform)) changes.push("자리 옮김");
        if (before.name !== part.name) changes.push(`이름을 ${part.name}(으)로`);
        return changes.map((change) => `${part.name} ${change}`);
      }),
    );
    const changes = inner.flat();
    return changes.length ? changes : ["합친 방법을 바꿈"];
  }
  const changes: string[] = [];
  const a = old as unknown as Record<string, unknown>;
  const b = now as unknown as Record<string, unknown>;
  if (now.type === "wheel" && old.type === "wheel" && !(same(old.outer, now.outer) && same(old.foot, now.foot))) {
    const [from, to] = await Promise.all([wheelSize(old), wheelSize(now)]);
    for (const [key, label] of [["heightMm", "높이"], ["rimMm", "입구"], ["bellyMm", "몸통"], ["baseMm", "바닥"]] as const) {
      const [x, y] = [from[key], to[key]];
      if (x !== null && y !== null && Math.abs(x - y) >= 0.05) changes.push(step(label, x, y));
    }
    // 두께나 입술을 바꾸면 치수를 지키느라 옆선도 조금 움직인다.
    if (!changes.length && !same(old.outer, now.outer) && old.wallMm === now.wallMm && same(old.lip, now.lip)) changes.push("옆선을 고침");
  }
  for (const key of Object.keys(b)) {
    if (key === "outer" || key === "photo" || same(a[key], b[key])) continue;
    const label = now.type === "feet" && key === "leanDeg" ? "벌어진 각도" : (NAMES[key] ?? "모양");
    const [x, y] = [a[key], b[key]];
    changes.push(typeof x === "number" && typeof y === "number" ? step(label, x, y, key.endsWith("Deg") ? "도" : " mm") : `${label}을(를) 고침`);
  }
  return [...new Set(changes)];
}

async function objectChanges(old: SceneObject, now: SceneObject): Promise<string[]> {
  const changes = await shapeChanges(old.generator, now.generator);
  if (!same(old.transform.position, now.transform.position)) changes.push("자리 옮김");
  if (!same(old.transform.rotationQuaternion, now.transform.rotationQuaternion)) changes.push("돌림");
  if (!same(old.coats, now.coats)) {
    changes.push(now.coats.length ? `유약을 ${now.coats.map((coat) => coat.glaze.name).join(", ")}(으)로` : "유약을 벗김");
  }
  if (!same(old.firing, now.firing)) changes.push(now.firing ? "따로 굽는 소성을 바꿈" : "프로젝트 소성을 따르게 함");
  if (!same(old.mold, now.mold)) changes.push(!now.mold ? "석고 몰드를 없앰" : old.mold ? "석고 몰드를 고침" : "석고 몰드를 만듦");
  if (!same(old.textures, now.textures)) {
    changes.push(now.textures.length ? `표면 문양을 ${now.textures.map(textureName).join(", ")}(으)로` : "표면 문양을 없앰");
  }
  if (!same(old.touch, now.touch)) changes.push(now.touch ? `손맛을 ${touchText(now.touch, hasCoils(now.generator))}(으)로` : "손맛을 없앰");
  if (old.name !== now.name) changes.push(`이름 바꿈 (전에는 ${old.name})`);
  return changes;
}

/** 사용자가 읽을 말로 적은 변화. */
export async function changesBetween(old: Project, now: Project): Promise<string[]> {
  const before = new Map(old.objects.map((o) => [o.id, o]));
  const after = new Set(now.objects.map((o) => o.id));
  const lines: string[] = [];
  for (const object of now.objects) {
    const known = before.get(object.id);
    if (!known) lines.push(`${object.name} 새로 만듦`);
    else if (!same(known, object)) lines.push(...(await objectChanges(known, object)).map((change) => `${object.name} ${change}`));
  }
  for (const object of old.objects) if (!after.has(object.id)) lines.push(`${object.name} 없앰`);
  if (!same(old.clay, now.clay)) lines.push(`점토를 ${now.clay.name}(으)로 고침`);
  if (!same(old.firing, now.firing)) lines.push(`소성을 ${now.firing.name}(으)로 고침`);
  return lines;
}

/** 말이 처음 보거나 달라진 객체. */
export const freshObjects = (old: Project | null, now: Project) =>
  now.objects.filter((object) => !same(old?.objects.find((o) => o.id === object.id), object));
