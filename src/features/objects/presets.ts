import type { Generator, Point, SceneObject, Transform, Vec3 } from "../../bridge/model";

export type ShapeKind = Exclude<Generator["type"], "boolean" | "sculpted">;

export const SHAPE_LABELS: Record<ShapeKind, string> = {
  extrusion: "평판",
  box: "박스",
  cylinder: "원통",
  coil: "코일",
  sweep: "손잡이",
};

const at = (position: Vec3): Transform => ({ position, rotationQuaternion: [0, 0, 0, 1] });

/** 코일 기물에서 바닥부터 잰 높이 y의 벽 중심 반지름. 제어점 사이는 직선으로 어림한다. */
function coilRadiusAt(path: Point[], coilMm: number, y: number): number {
  const target = y - coilMm / 2 + path[0][1];
  const i = Math.max(1, path.findIndex((p) => p[1] >= target));
  const [a, b] = target > path[path.length - 1][1] ? path.slice(-2) : [path[i - 1], path[i]];
  const t = Math.min(1, Math.max(0, (target - a[1]) / (b[1] - a[1])));
  return a[0] + t * (b[0] - a[0]);
}

/** 합치거나 조각한 형상이면 기준이 되는 처음 형상. 기준 파트의 배치는 합친 객체와 같다. */
const foundation = (generator: Generator): Generator => {
  if (generator.type === "boolean") return foundation(generator.parts[0].generator);
  return generator.type === "sculpted" ? foundation(generator.source) : generator;
};

/** 손으로 조각한 부분이 들어 있는 형상인지. */
export function isSculpted(generator: Generator): boolean {
  if (generator.type === "boolean") return generator.parts.some((part) => isSculpted(part.generator));
  return generator.type === "sculpted";
}

/** 속이 비어 무언가를 담을 수 있는 형상인지. */
export function isVessel(generator: Generator): boolean {
  const shape = foundation(generator);
  return shape.type === "coil" || ("wallMm" in shape && shape.wallMm !== null);
}

/** 손잡이는 선택한 기물의 벽 가운데에 끝이 묻히도록 높이에 맞춰 만든다. */
function handleFor(target: SceneObject | null): { transform: Transform; generator: Generator } {
  let half = 25;
  let position: Vec3 = [0, 40, 0];
  // 위아래 끝을 벽의 기울기에 맞춰 안팎으로 옮기는 거리
  let [top, bottom] = [0, 0];
  const shape = target && foundation(target.generator);
  if (target && (shape?.type === "cylinder" || shape?.type === "box")) {
    const outer = (shape.type === "cylinder" ? shape.diameterMm : shape.widthMm) / 2;
    const [x, y, z] = target.transform.position;
    half = Math.max(12, shape.heightMm * 0.28);
    position = [x + outer - (shape.wallMm ?? 4) / 2, y + shape.heightMm / 2, z];
  }
  if (target && shape?.type === "coil") {
    const height = shape.path[shape.path.length - 1][1] - shape.path[0][1] + shape.coilMm;
    const [x, y, z] = target.transform.position;
    const radius = (at: number) => coilRadiusAt(shape.path, shape.coilMm, at);
    half = Math.max(12, height * 0.28);
    const base = radius(height / 2);
    [top, bottom] = [radius(height / 2 + half) - base, radius(height / 2 - half) - base];
    position = [x + base, y + height / 2, z];
  }
  const round = (value: number) => Math.round(value * 10) / 10;
  return {
    transform: at(position),
    generator: {
      type: "sweep",
      path: [
        [round(top), round(half)],
        [round(half * 1.1), round(half * 0.85)],
        [round(half * 1.15), round(-half * 0.4)],
        [round(bottom), round(-half)],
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
    case "coil": {
      const outer = Math.max(...generator.path.map((p) => p[0])) + generator.coilMm / 2;
      return [-outer, outer];
    }
    case "sculpted":
      return spanX(generator.source);
    case "boolean": {
      const spans = generator.parts.map((part) =>
        spanX(part.generator).map((x) => x + part.transform.position[0]),
      );
      return [Math.min(...spans.map((s) => s[0])), Math.max(...spans.map((s) => s[1]))];
    }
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
  coil: {
    type: "coil",
    path: [[38, 0], [50, 35], [46, 75], [32, 100]],
    coilMm: 9,
    baseMm: 7,
    smoothed: false,
  },
};
