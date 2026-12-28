import type { Generator, SceneObject, Transform, Vec3 } from "../../bridge/model";

export type ShapeKind = Exclude<Generator["type"], "boolean" | "sculpted" | "lid">;

export const SHAPE_LABELS: Record<ShapeKind, string> = {
  extrusion: "평판",
  box: "박스",
  cylinder: "원통",
  coil: "코일",
  bowl: "볼",
  sweep: "손잡이",
  spout: "물대",
};

const at = (position: Vec3): Transform => ({ position, rotationQuaternion: [0, 0, 0, 1] });

/** 합치거나 조각한 형상이면 기준이 되는 처음 형상. 기준 파트의 배치는 합친 객체와 같다. */
const foundation = (generator: Generator): Generator => {
  if (generator.type === "boolean") return foundation(generator.parts[0].generator);
  return generator.type === "sculpted" ? foundation(generator.source) : generator;
};

/** 뚜껑이거나 뚜껑에 구멍을 낸 것인지. */
export const isLid = (generator: Generator) => foundation(generator).type === "lid";

/** 손잡이나 물대를 붙일 가장 가까운 기물. */
export function hostFor(part: SceneObject, objects: SceneObject[]): SceneObject | null {
  if (part.generator.type !== "sweep" && part.generator.type !== "spout") return null;
  const [x, , z] = part.transform.position;
  const distance = ({ transform: { position } }: SceneObject) => Math.hypot(position[0] - x, position[2] - z);
  const vessels = objects.filter((object) => object !== part && isVessel(object.generator));
  return vessels.sort((a, b) => distance(a) - distance(b))[0] ?? null;
}

/** 손으로 조각한 부분이 들어 있는 형상인지. */
export function isSculpted(generator: Generator): boolean {
  if (generator.type === "boolean") return generator.parts.some((part) => isSculpted(part.generator));
  return generator.type === "sculpted";
}

/** 속이 비어 무언가를 담을 수 있는 형상인지. */
export function isVessel(generator: Generator): boolean {
  const shape = foundation(generator);
  return shape.type === "coil" || shape.type === "bowl" || ((shape.type === "box" || shape.type === "cylinder") && shape.wallMm !== null);
}

/** 바닥이 y=0인 몸통의 높이와, 높이마다 벽 가운데까지의 거리(X 방향). */
interface Body {
  height: number;
  wallAt(y: number): number;
}

function bodyOf(generator: Generator): Body | null {
  const shape = foundation(generator);
  switch (shape.type) {
    case "cylinder":
    case "box": {
      const outer = (shape.type === "cylinder" ? shape.diameterMm : shape.widthMm) / 2;
      return { height: shape.heightMm, wallAt: () => outer - (shape.wallMm ?? 4) / 2 };
    }
    case "bowl": {
      const { diameterMm, heightMm, footMm, wallMm } = shape;
      const rise = heightMm - wallMm / 2;
      return {
        height: heightMm,
        wallAt: (y) => {
          const t = 1 - Math.min(1, Math.max(0, y / rise));
          return (footMm + (diameterMm - footMm) * Math.sqrt(1 - t * t) - wallMm) / 2;
        },
      };
    }
    case "coil": {
      const { path, coilMm } = shape;
      return {
        height: path[path.length - 1][1] - path[0][1] + coilMm,
        // 제어점 사이는 직선으로 어림한다.
        wallAt: (y) => {
          const target = y - coilMm / 2 + path[0][1];
          const i = Math.max(1, path.findIndex((p) => p[1] >= target));
          const [a, b] = target > path[path.length - 1][1] ? path.slice(-2) : [path[i - 1], path[i]];
          const t = Math.min(1, Math.max(0, (target - a[1]) / (b[1] - a[1])));
          return a[0] + t * (b[0] - a[0]);
        },
      };
    }
    default:
      return null;
  }
}

const round = (value: number) => Math.round(value * 10) / 10;

/** 손잡이는 선택한 기물의 벽 가운데에 끝이 묻히도록 높이에 맞춰 만든다. */
function handleFor(target: SceneObject | null): { transform: Transform; generator: Generator } {
  const body = target && bodyOf(target.generator);
  let half = 25;
  let position: Vec3 = [0, 40, 0];
  // 위아래 끝을 벽의 기울기에 맞춰 안팎으로 옮기는 거리
  let [top, bottom] = [0, 0];
  if (body) {
    const [x, y, z] = target.transform.position;
    const middle = body.height / 2;
    half = Math.max(12, body.height * 0.28);
    const base = body.wallAt(middle);
    [top, bottom] = [body.wallAt(middle + half) - base, body.wallAt(middle - half) - base];
    position = [x + base, y + middle, z];
  }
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

/** 물대는 손잡이의 맞은편에, 끝이 입구보다 조금 높게 오도록 만든다. 낮으면 가득 채울 수 없다. */
function spoutFor(target: SceneObject | null): { transform: Transform; generator: Generator } {
  const body = (target && bodyOf(target.generator)) ?? { height: 90, wallAt: () => 0 };
  const root = body.height * 0.4;
  const start = body.wallAt(root);
  // 배가 부른 기물에서는 가장 넓은 곳을 비껴 올라간다.
  const belly = Math.max(...[0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1].map((t) => body.wallAt(body.height * t))) - start;
  const up = body.height - root + 4;
  const out = belly + Math.max(28, up * 0.85);
  const base = Math.min(36, Math.max(18, body.height * 0.33));
  const [x, y, z] = target?.transform.position ?? [0, 0, 0];
  return {
    transform: { position: [round(x - start), round(y + root), z], rotationQuaternion: [0, 1, 0, 0] },
    generator: {
      type: "spout",
      path: [
        [0, 0],
        [round(out * 0.45), round(up * 0.22)],
        [round(out * 0.72), round(up * 0.68)],
        [round(out), round(up)],
      ],
      baseMm: round(base),
      tipMm: round(Math.max(12, base * 0.5)),
      wallMm: 3,
      strainerMm: null,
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
    case "bowl":
      return [-generator.diameterMm / 2, generator.diameterMm / 2];
    case "lid": {
      const { opening, overhangMm } = generator;
      const half = (opening.type === "round" ? opening.diameterMm : opening.widthMm) / 2 + overhangMm;
      return [-half, half];
    }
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

/** 새 파트를 기존 파트의 오른쪽에 놓는다. 손잡이와 물대는 선택한 기물에 맞춘다. */
export function createShape(kind: ShapeKind, objects: SceneObject[], selected: SceneObject | null) {
  const name = SHAPE_LABELS[kind];
  if (kind === "sweep") return { name, ...handleFor(selected) };
  if (kind === "spout") return { name, ...spoutFor(selected) };
  const generator = DEFAULTS[kind];
  const right = Math.max(...objects.map((o) => o.transform.position[0] + spanX(o.generator)[1]));
  const x = objects.length ? Math.ceil(right + GAP_MM - spanX(generator)[0]) : 0;
  return { name, transform: at([x, 0, 0]), generator };
}

const DEFAULTS: Record<Exclude<ShapeKind, "sweep" | "spout">, Generator> = {
  extrusion: {
    type: "extrusion",
    outline: [[-50, -40], [50, -40], [50, 40], [-50, 40]],
    thicknessMm: 6,
  },
  box: { type: "box", widthMm: 90, depthMm: 70, heightMm: 60, wallMm: 5 },
  cylinder: { type: "cylinder", diameterMm: 80, heightMm: 90, wallMm: 4 },
  bowl: { type: "bowl", diameterMm: 120, heightMm: 60, footMm: 45, wallMm: 6 },
  coil: {
    type: "coil",
    path: [[38, 0], [50, 35], [46, 75], [32, 100]],
    coilMm: 9,
    baseMm: 7,
    smoothed: false,
  },
};
