import type { Generator, SceneObject, Transform, Vec3 } from "../../bridge/model";

export type ShapeKind = Generator["type"];

export const SHAPE_LABELS: Record<ShapeKind, string> = {
  extrusion: "평판",
  box: "박스",
  cylinder: "원통",
  sweep: "손잡이",
};

const at = (position: Vec3): Transform => ({ position, rotationQuaternion: [0, 0, 0, 1] });

/** 손잡이는 선택한 컵의 벽 가운데에 끝이 묻히도록 높이에 맞춰 만든다. */
function handleFor(target: SceneObject | null): { transform: Transform; generator: Generator } {
  let half = 25;
  let position: Vec3 = [0, 40, 0];
  const shape = target?.generator;
  if (target && (shape?.type === "cylinder" || shape?.type === "box")) {
    const outer = (shape.type === "cylinder" ? shape.diameterMm : shape.widthMm) / 2;
    const [x, y, z] = target.transform.position;
    half = Math.max(12, shape.heightMm * 0.28);
    position = [x + outer - (shape.wallMm ?? 4) / 2, y + shape.heightMm / 2, z];
  }
  const round = (value: number) => Math.round(value * 10) / 10;
  return {
    transform: at(position),
    generator: {
      type: "sweep",
      path: [
        [0, round(half)],
        [round(half * 1.1), round(half * 0.85)],
        [round(half * 1.15), round(-half * 0.4)],
        [0, round(-half)],
      ],
      widthMm: 14,
      thicknessMm: 7,
    },
  };
}

/** 객체 자신의 축 기준 X 방향 범위. 회전은 따지지 않는다. */
function spanX(generator: Generator): [number, number] {
  switch (generator.type) {
    case "box":
      return [-generator.widthMm / 2, generator.widthMm / 2];
    case "cylinder":
      return [-generator.diameterMm / 2, generator.diameterMm / 2];
    default: {
      const xs = (generator.type === "extrusion" ? generator.outline : generator.path).map((p) => p[0]);
      return [Math.min(...xs), Math.max(...xs)];
    }
  }
}

const GAP_MM = 20;

/** 새 파트를 기존 파트의 오른쪽에 놓는다. 손잡이는 선택한 기물에 붙인다. */
export function createShape(kind: ShapeKind, objects: SceneObject[], selected: SceneObject | null) {
  const name = SHAPE_LABELS[kind];
  if (kind === "sweep") return { name, ...handleFor(selected) };
  const generator = DEFAULTS[kind];
  const right = Math.max(...objects.map((o) => o.transform.position[0] + spanX(o.generator)[1]));
  const x = objects.length ? Math.ceil(right + GAP_MM - spanX(generator)[0]) : 0;
  return { name, transform: at([x, 0, 0]), generator };
}

const DEFAULTS: Record<Exclude<ShapeKind, "sweep">, Generator> = {
  extrusion: {
    type: "extrusion",
    outline: [[-50, -40], [50, -40], [50, 40], [-50, 40]],
    thicknessMm: 6,
  },
  box: { type: "box", widthMm: 90, depthMm: 70, heightMm: 60, wallMm: 5 },
  cylinder: { type: "cylinder", diameterMm: 80, heightMm: 90, wallMm: 4 },
};
