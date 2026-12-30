import * as THREE from "three";
import { coilView, generateMesh, trayView, wheelSection } from "../../bridge/commands";
import type { Coil, DocumentView, FeetForm, Generator, Part, Plan, Point, Tray, SceneObject, Transform, Vec3 } from "../../bridge/model";
import { circleOf, settleCoil } from "../coil/coil";
import { sizeOf } from "../freeform/freeform";
import { changeForm, FEET_KINDS, grounded, kindOf, notchesFor } from "../feet/feet";
import { dividersFor, reshape, settle } from "../tray/tray";
import { partAt, withPart, type PartPath } from "../inspector/parts";

/** 대화로 온 값은 형식을 믿을 수 없다. */
export type Args = Record<string, unknown>;

export const isRecord = (value: unknown): value is Args =>
  typeof value === "object" && value !== null && !Array.isArray(value);

export function textArg(args: Args, key: string): string | undefined {
  const value = args[key];
  if (value === undefined || value === null) return undefined;
  if (typeof value !== "string" || !value.trim()) throw new Error(`${key}는 빈칸이 아닌 글자여야 합니다`);
  return value.trim();
}

export function numberArg(args: Args, key: string): number | undefined {
  const value = args[key];
  if (value === undefined || value === null) return undefined;
  if (typeof value !== "number" || !Number.isFinite(value)) throw new Error(`${key}는 숫자여야 합니다`);
  return value;
}

export function vectorArg(args: Args, key: string): Vec3 | undefined {
  const value = args[key];
  if (value === undefined || value === null) return undefined;
  if (!Array.isArray(value) || value.length !== 3 || !value.every(Number.isFinite)) {
    throw new Error(`${key}는 [x, y, z] 숫자 세 개여야 합니다`);
  }
  return value as Vec3;
}

export function recordArg(args: Args, key: string): Args | undefined {
  const value = args[key];
  if (value === undefined || value === null) return undefined;
  if (!isRecord(value)) throw new Error(`${key}는 {이름: 값} 형식이어야 합니다`);
  return value;
}

export function findObject(doc: DocumentView, wanted: string | undefined, selectedIds: string[]): SceneObject {
  const { objects } = doc.project;
  if (wanted === undefined) {
    const chosen = objects.filter((o) => selectedIds.includes(o.id));
    if (chosen.length === 1) return chosen[0];
    if (!chosen.length && objects.length === 1) return objects[0];
    throw new Error(`어느 객체인지 정해 주세요. 지금 있는 객체: ${objects.map((o) => o.name).join(", ") || "없음"}`);
  }
  const found = objects.filter((o) => o.id === wanted || o.name === wanted);
  if (found.length === 1) return found[0];
  if (found.length) throw new Error(`'${wanted}' 이름의 객체가 ${found.length}개입니다. ID로 골라 주세요: ${found.map((o) => o.id).join(", ")}`);
  throw new Error(`'${wanted}' 객체가 없습니다. 지금 있는 객체: ${objects.map((o) => o.name).join(", ") || "없음"}`);
}

function partsOf(generator: Generator, base: PartPath = []): { path: PartPath; part: Part }[] {
  if (generator.type !== "boolean") return [];
  return generator.parts.flatMap((part, i) => {
    const path = [...base, i];
    return [{ path, part }, ...partsOf(part.generator, path)];
  });
}

/** 고칠 대상. 파트가 아니면 path가 비어 있다. */
export interface Target {
  object: SceneObject;
  path: PartPath;
  part: Part;
}

export function findTarget(object: SceneObject, wanted: string | undefined): Target {
  if (wanted === undefined) return { object, path: [], part: object };
  const all = partsOf(object.generator);
  const found = all.filter(({ path, part }) => path.join(".") === wanted || part.name === wanted);
  if (found.length === 1) return { object, ...found[0] };
  const list = all.map(({ path, part }) => `${path.join(".")} ${part.name}`).join(", ");
  throw new Error(`'${object.name}'에서 '${wanted}' 파트를 ${found.length ? "하나로 정할 수" : "찾을 수"} 없습니다. 파트: ${list || "없음"}`);
}

/** 손잡이를 붙이거나 구멍을 낸 기물이면 바탕이 된 첫 파트까지 들어간다. */
export function foundationOf(target: Target): Target {
  const { generator } = target.part;
  if (generator.type !== "boolean") return target;
  return foundationOf({ ...target, path: [...target.path, 0], part: generator.parts[0] });
}

/** 대상의 값만 바꾼 객체. */
export function changed({ object, path, part }: Target, next: Partial<Part>): SceneObject {
  if (!path.length) return { ...object, ...next };
  if (!partAt(object.generator, path)) return object;
  return grounded(object, { ...object, generator: withPart(object.generator, path, { ...part, ...next }) });
}

/** 대화에서 바꾸면 안 되거나 다른 도구로 바꾸는 값. */
const FIXED = new Set(["type", "photo", "parts", "mesh", "source", "operation"]);
const FOOT = { diameterMm: 60, widthMm: 5, heightMm: 5 };

const PLANS: Plan["type"][] = ["polygon", "rectangle", "ellipse", "drawn"];

/** 굽에서 다리로, 다리에서 굽으로 바꿀 때 크기는 지금 것에서 어림한다. */
function formFrom(now: FeetForm, wanted: Args): FeetForm {
  const kind = wanted.type === "ring" ? "ring" : (wanted.shape ?? (now.type === "legs" ? now.shape : "round"));
  const known = FEET_KINDS.find(({ value }) => value === kind);
  if (!known || (wanted.type !== undefined && wanted.type !== "ring" && wanted.type !== "legs")) {
    throw new Error("form은 {type: ring}이거나 {type: legs, shape: round | slab | ball}입니다");
  }
  if (wanted.type === undefined && wanted.shape === undefined) return now;
  return known.value === kindOf(now) ? now : changeForm(now, known.value);
}

/** 값을 덮어쓸 바탕. 없던 굽과 칸막이는 기본값에서, 손잡이의 끝은 시작과 같은 크기에서, 다른 바닥 모양은 지금 크기에서 시작한다. */
function startOf(key: string, now: unknown, wanted: unknown, whole: Args): unknown {
  if (now === null && key === "foot") return FOOT;
  if (now === null && key === "end") return { widthMm: whole.widthMm, thicknessMm: whole.thicknessMm };
  if (now === null && key === "dividers") return dividersFor(whole as unknown as Tray);
  if (now === null && key === "notches") return notchesFor(8);
  if (key === "form" && isRecord(wanted)) return formFrom(now as FeetForm, wanted);
  if (key === "plan" && isRecord(wanted)) {
    const type = PLANS.find((plan) => plan === wanted.type);
    if (wanted.type !== undefined && !type) throw new Error(`plan.type은 ${PLANS.join(", ")} 가운데 하나입니다`);
    if (!now && !type) throw new Error("지금 바닥이 둥급니다. plan.type도 함께 정해 주세요");
    if (type) return reshape((now as Plan | null) ?? circleOf(whole as unknown as Coil), type);
  }
  return now;
}

/** 준 값만 덮어쓴다. 없는 이름은 조용히 넘기지 않고 알린다. */
export function overlay(generator: Generator, patch: Args): Generator {
  const merge = (base: Args, changes: Args, at: string): Args => {
    const next = { ...base };
    for (const [key, value] of Object.entries(changes)) {
      if (at === "" && key === "type" && value === generator.type) continue;
      if (!(key in base) || (at === "" && FIXED.has(key))) {
        const known = Object.keys(base).filter((k) => at !== "" || !FIXED.has(k));
        throw new Error(`${at}${key}는 바꿀 수 있는 값이 아닙니다. 바꿀 수 있는 값: ${known.join(", ") || "없음"}`);
      }
      const old = startOf(key, base[key], value, { ...base, ...changes });
      next[key] = isRecord(value) && isRecord(old) ? merge(old, value, `${at}${key}.`) : value;
    }
    return next;
  };
  // 날은 세우지 않았으면 값에 없다.
  const base = generator.type === "freeform" ? { ...generator, edges: generator.edges ?? [] } : generator;
  const next = merge(base as unknown as Args, patch, "") as unknown as Generator;
  if (next.type === "freeform" && generator.type === "freeform") {
    const same = next.rings.length === generator.rings.length && next.rings[0]?.length === generator.rings[0].length;
    return same || "edges" in patch ? next : { ...next, edges: [] };
  }
  if (next.type === "coil" && generator.type === "coil") return settleCoil(generator, next);
  if (next.type !== "tray" || generator.type !== "tray") return next;
  return settle(generator, next.dividers && !next.dividers.cuts?.length ? { ...next, dividers: null } : next);
}

export function degreesOf({ rotationQuaternion }: Transform): Vec3 {
  const euler = new THREE.Euler().setFromQuaternion(new THREE.Quaternion(...rotationQuaternion));
  return [euler.x, euler.y, euler.z].map(THREE.MathUtils.radToDeg) as Vec3;
}

export function quaternionOf(degrees: Vec3): Transform["rotationQuaternion"] {
  const [x, y, z] = degrees.map(THREE.MathUtils.degToRad);
  return new THREE.Quaternion().setFromEuler(new THREE.Euler(x, y, z)).toArray() as Transform["rotationQuaternion"];
}

/** 읽기 쉽게 소수 둘째 자리까지만 남긴다. */
export function tidy<T>(value: T): T {
  return JSON.parse(JSON.stringify(value), (_, v: unknown) => (typeof v === "number" ? Math.round(v * 100) / 100 || 0 : v)) as T;
}

/** 물레 기물을 실제로 잰 치수. set_wheel_size에 쓰는 이름과 같다. */
export async function wheelSize(generator: Extract<Generator, { type: "wheel" }>) {
  const { heightMm, rimMm, belly, baseMm } = await wheelSection(generator);
  return { heightMm, rimMm, bellyMm: belly?.diameterMm ?? null, baseMm };
}

/** 대화에 보낼 모양 설명. 화면에만 쓰는 값은 뺀다. */
export async function describe(generator: Generator, path: PartPath = []): Promise<unknown> {
  switch (generator.type) {
    case "wheel": {
      const { photo, ...shape } = generator;
      return { ...shape, measured: await wheelSize(generator), ...(photo && { tracedFromPhoto: true }) };
    }
    case "coil": {
      const rows = await coilView(generator);
      return { ...generator, stacked: { rows: rows.length, diametersMm: rows.map((r) => r.diameterMm) } };
    }
    case "freeform":
      return { ...generator, measured: { widthMm: sizeOf(generator, 0), heightMm: sizeOf(generator, 1), depthMm: sizeOf(generator, 2) } };
    case "tray": {
      const { cells } = await trayView(generator);
      const span = (points: Point[], axis: 0 | 1) => {
        const values = points.map((p) => p[axis]);
        return [Math.min(...values), Math.max(...values)];
      };
      const measuredCells = cells.map(({ outline, capacityMl }, cell) => ({
        cell,
        x: span(outline, 0),
        z: span(outline, 1),
        capacityMl,
      }));
      return { ...generator, ...(cells.length && { measuredCells }) };
    }
    case "boolean":
      return {
        type: generator.operation === "union" ? "합친 객체" : "깎아 낸 객체",
        parts: await Promise.all(
          generator.parts.map(async (part, i) => ({
            path: [...path, i].join("."),
            name: part.name,
            position: part.transform.position,
            rotationDeg: degreesOf(part.transform),
            shape: await describe(part.generator, [...path, i]),
          })),
        ),
      };
    case "sculpted": {
      return { type: "손으로 빚은 객체", note: "값으로 모양을 바꿀 수 없습니다", madeFrom: await describe(generator.source) };
    }
    default:
      return generator;
  }
}

export interface PierceSpot {
  where: "wall" | "floor" | "top";
  angleDeg: number;
  heightMm: number;
  distanceMm: number;
}

/** 말로 정한 자리에서 만나는 표면. 객체 자신의 축 기준이다. */
export async function surfaceAt(generator: Generator, spot: PierceSpot): Promise<{ point: Vec3; normal: Vec3 }> {
  const { positions, indices } = await generateMesh(generator);
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.computeBoundingBox();
  const { min, max } = geometry.boundingBox!;
  const far = min.distanceTo(max) + 10;
  const angle = THREE.MathUtils.degToRad(spot.angleDeg);
  const out = new THREE.Vector3(Math.cos(angle), 0, Math.sin(angle));
  const origin = out.clone().multiplyScalar(spot.where === "wall" ? far : spot.distanceMm);
  origin.y = { wall: min.y + spot.heightMm, floor: min.y - 10, top: max.y + 10 }[spot.where];
  const direction = {
    wall: out.clone().negate(),
    floor: new THREE.Vector3(0, 1, 0),
    top: new THREE.Vector3(0, -1, 0),
  }[spot.where];
  const hit = new THREE.Raycaster(origin, direction).intersectObject(new THREE.Mesh(geometry), false)[0];
  geometry.dispose();
  if (!hit?.face) throw new Error("그 자리에는 뚫을 벽이 없습니다. 높이나 거리를 확인해 주세요");
  return { point: hit.point.toArray(), normal: hit.face.normal.toArray() };
}
