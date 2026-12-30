import type { Feet, FeetForm, Generator, Plan, SceneObject } from "../../bridge/model";
import { ringSize } from "../freeform/freeform";
import { foundation } from "../objects/presets";
import { planSize } from "../tray/tray";

/** 화면에서 고르는 종류. */
export type FeetKind = "ring" | Extract<FeetForm, { type: "legs" }>["shape"];

export const FEET_KINDS: { value: FeetKind; label: string }[] = [
  { value: "ring", label: "굽" },
  { value: "round", label: "기둥" },
  { value: "slab", label: "판" },
  { value: "ball", label: "공" },
];

export const kindOf = (form: FeetForm): FeetKind => (form.type === "ring" ? "ring" : form.shape);

/** 따로 이름을 짓지 않았을 때의 이름. */
export const feetName = (form: FeetForm) => (form.type === "ring" ? "굽" : "다리");

const round = (value: number) => Math.round(value * 2) / 2;
const between = (value: number, low: number, high: number) => round(Math.min(high, Math.max(low, value)));

/** 굽이나 다리가 붙어 있으면 바닥에서 땅까지의 높이, 없으면 0. */
export function feetDrop(generator: Generator): number {
  if (generator.type === "sculpted") return feetDrop(generator.source);
  if (generator.type !== "boolean") return 0;
  const feet = generator.operation === "union" && generator.parts.slice(1).find((part) => part.generator.type === "feet");
  return feet && feet.generator.type === "feet" ? feet.generator.heightMm : feetDrop(generator.parts[0].generator);
}

/** 굽 높이가 달라졌으면 땅에 선 채로 있도록 객체 자신의 위아래로 옮긴다. 자리를 직접 옮긴 편집은 그대로 둔다. */
export function grounded(before: SceneObject, after: SceneObject): SceneObject {
  const lift = feetDrop(after.generator) - feetDrop(before.generator);
  if (!lift || JSON.stringify(before.transform) !== JSON.stringify(after.transform)) return after;
  const { position, rotationQuaternion } = after.transform;
  const [x, y, z, w] = rotationQuaternion;
  const up = [2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)];
  return {
    ...after,
    transform: { rotationQuaternion, position: position.map((v, i) => v + up[i] * lift) as typeof position },
  };
}

/** 깎은 굽을 지워야 붙일 수 있는 물레 기물인지. */
export function carved(generator: Generator): boolean {
  const shape = foundation(generator);
  return shape.type === "wheel" && shape.foot !== null;
}

/** 굽이나 다리를 붙일 바닥이 있는지. */
export function takesFeet(generator: Generator): boolean {
  return baseOf(generator) !== null && !carved(generator) && feetDrop(generator) === 0;
}

function cornersIn(plan: Plan): number {
  if (plan.type === "ellipse") return 0;
  return plan.type === "polygon" ? plan.sides : plan.type === "rectangle" ? 4 : plan.outline.length;
}

/** 바닥의 [너비, 깊이]와 모서리 수. 기본 크기를 고르는 데 쓴다. */
function baseOf(generator: Generator): { size: [number, number]; corners: number } | null {
  const shape = foundation(generator);
  const circle = (diameter: number) => ({ size: [diameter, diameter] as [number, number], corners: 0 });
  switch (shape.type) {
    case "box":
      return { size: [shape.widthMm, shape.depthMm], corners: 4 };
    case "cylinder":
      return circle(shape.diameterMm);
    case "bowl":
      return circle(Math.max(shape.footMm, shape.diameterMm * 0.35));
    case "coil":
      if (shape.plan) {
        const [w, d] = planSize(shape.plan);
        return { size: [w + shape.coilMm, d + shape.coilMm], corners: cornersIn(shape.plan) };
      }
      return circle(2 * shape.path[0][0] + shape.coilMm);
    case "freeform": {
      const size = (axis: 0 | 2) => ringSize(shape.rings, 0, axis);
      return { size: [size(0), size(2)], corners: 0 };
    }
    case "wheel":
      return circle(Math.max(2 * shape.outer[0][0], Math.max(...shape.outer.map((p) => p[0])) / 2));
    case "extrusion":
      return {
        size: planSize({ type: "drawn", outline: shape.outline, cornerMm: 0 }),
        corners: shape.outline.length,
      };
    case "tray": {
      const { plan } = shape;
      const less = 2 * shape.heightMm * Math.tan((shape.leanDeg * Math.PI) / 180);
      const [w, d] = planSize(plan);
      return { size: [w - less, d - less], corners: cornersIn(plan) };
    }
    default:
      return null;
  }
}

/** 기물 바닥에 어울리는 크기의 굽이나 다리. */
export function feetFor(kind: FeetKind, generator: Generator): Feet {
  const base = baseOf(generator) ?? { size: [100, 100], corners: 0 };
  const small = Math.min(...base.size);
  const common = { type: "feet" as const, leanDeg: 0, turnDeg: 0 };
  if (kind === "ring") {
    return {
      ...common,
      form: { type: "ring", widthMm: between(small * 0.07, 4, 10), notches: null },
      heightMm: between(small * 0.1, 6, 15),
      insetMm: between(small * 0.06, 2, 12),
      flareMm: 2,
    };
  }
  const widthMm = between(small * (kind === "slab" ? 0.28 : 0.17), 8, kind === "slab" ? 50 : 30);
  // 모서리가 넷이나 다섯이면 모서리마다, 나머지는 흔들리지 않는 셋.
  const count = base.corners === 4 || base.corners === 5 ? base.corners : 3;
  return {
    ...common,
    form: {
      type: "legs",
      shape: kind,
      count,
      widthMm,
      tipMm: round(widthMm * 0.75),
      thicknessMm: between(small * 0.07, 5, 10),
    },
    heightMm: kind === "ball" ? round(widthMm * 0.7) : between(small * 0.2, 10, 40),
    insetMm: between(small * 0.05, 2, 10),
    flareMm: 3,
  };
}

/** 자리와 벌어짐은 지키고 종류를 바꾼다. 크기는 지금 크기에서 어림한다. */
export function changeKind(feet: Feet, kind: FeetKind): Feet {
  const form = changeForm(feet.form, kind);
  if (kind !== "ball") return { ...feet, form };
  return { ...feet, form, leanDeg: 0, heightMm: round(form.widthMm * 0.7) };
}

export function changeForm(form: FeetForm, kind: FeetKind): FeetForm {
  const thick = form.type === "ring" ? form.widthMm : form.shape === "slab" ? form.thicknessMm : null;
  if (kind === "ring") {
    return { type: "ring", widthMm: thick ?? between(form.widthMm * 0.45, 4, 10), notches: null };
  }
  const old = form.type === "legs" ? form : null;
  const wide = !old ? round(form.widthMm * 2.5) : old.shape === "slab" ? round(old.widthMm * 0.6) : old.widthMm;
  const widthMm = kind !== "slab" ? wide : old?.shape === "slab" ? old.widthMm : round(wide * 1.6);
  return {
    type: "legs",
    shape: kind,
    count: old?.count ?? 3,
    widthMm,
    tipMm: round(widthMm * 0.75),
    thicknessMm: thick ?? old?.thicknessMm ?? 6,
  };
}

/** 굽의 땅 쪽을 따낸 자리의 기본값. */
export const notchesFor = (heightMm: number) => ({
  count: 3,
  widthMm: round(Math.max(8, heightMm * 1.5)),
  heightMm: round(heightMm * 0.5),
});
