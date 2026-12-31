import type { Generator, Plan, Point, SceneObject, Transform, Vec3, Wheel } from "../../bridge/model";
import type { IconName } from "../../components/Icon";
import { firstOf, leftOf } from "../coil/coil";
import { extentOf, reachAt, thicknessAt } from "../freeform/freeform";
import { planSize } from "../tray/tray";
import { smoothSpans, spanAt } from "../profile/curve";

export type ShapeKind = Exclude<Generator["type"], "boolean" | "sculpted" | "lid" | "wheel" | "feet">;

export const SHAPE_LABELS: Record<ShapeKind, string> = {
  tray: "판 기물",
  extrusion: "평판",
  box: "박스",
  cylinder: "원통",
  coil: "코일",
  bowl: "핀치볼",
  freeform: "자유형",
  sweep: "손잡이",
  spout: "물대",
};

export type WheelKind = keyof typeof WHEEL_TEMPLATES;

const at = (position: Vec3): Transform => ({ position, rotationQuaternion: [0, 0, 0, 1] });

/** 합치거나 조각한 형상이면 기준이 되는 처음 형상. 기준 파트의 배치는 합친 객체와 같다. */
export const foundation = (generator: Generator): Generator => {
  if (generator.type === "boolean") return foundation(generator.parts[0].generator);
  return generator.type === "sculpted" ? foundation(generator.source) : generator;
};

/** 물레에서 시작한 형상이면 단면 도안을 만들 수 있다. */
export const isWheel = (generator: Generator) => foundation(generator).type === "wheel";

/** 목록과 속성에 보일 아이콘. */
export function iconOf(generator: Generator): IconName {
  switch (generator.type) {
    case "boolean":
      return "joined";
    case "sculpted":
    case "extrusion":
    case "box":
    case "cylinder":
    case "coil":
    case "freeform":
    case "sweep":
    case "spout":
    case "lid":
    case "feet":
      return generator.type;
    case "tray":
      return generator.dividers ? "divided" : "tray";
    case "bowl":
      return "pinch";
    case "wheel": {
      // 넓이와 높이의 비, 입구가 오므라든 정도로 기형을 짐작한다.
      const width = 2 * Math.max(...generator.outer.map((p) => p[0]));
      const ratio = (generator.outer[generator.outer.length - 1][1] - generator.outer[0][1]) / width;
      const mouth = (2 * generator.outer[generator.outer.length - 1][0]) / width;
      if (ratio >= 0.75 && mouth < 0.8) return "vase";
      return ratio < 0.25 ? "plate" : ratio < 0.75 ? "bowl" : ratio < 1.4 ? "cup" : "vase";
    }
  }
}

/** 뚜껑이거나 뚜껑에 구멍을 낸 것인지. */
export const isLid = (generator: Generator) => foundation(generator).type === "lid";

/** 손잡이, 물대, 떼어 낸 굽을 붙일 가장 가까운 기물. */
export function hostFor(part: SceneObject, objects: SceneObject[]): SceneObject | null {
  const { type } = part.generator;
  if (type !== "sweep" && type !== "spout" && type !== "feet") return null;
  const [x, , z] = part.transform.position;
  const distance = ({ transform: { position } }: SceneObject) => Math.hypot(position[0] - x, position[2] - z);
  const vessels = objects.filter((object) => object !== part && isVessel(object.generator));
  return vessels.sort((a, b) => distance(a) - distance(b))[0] ?? null;
}

/** 판, 코일, 핀칭, 자유형으로 빚는 기물인지. */
export const isHandBuilt = (generator: Generator) => isVessel(generator) && !isWheel(generator);

/** 손으로 조각한 부분이 들어 있는 형상인지. */
export function isSculpted(generator: Generator): boolean {
  if (generator.type === "boolean") return generator.parts.some((part) => isSculpted(part.generator));
  return generator.type === "sculpted";
}

/** 두께가 고르다고 볼 수 없어 점검이 필요한 형상인지. */
export function hasUnevenWall(generator: Generator): boolean {
  if (generator.type === "boolean") return generator.parts.some((part) => hasUnevenWall(part.generator));
  return generator.type === "sculpted" || generator.type === "freeform" || (generator.type === "wheel" && generator.inner !== null);
}

/** 속이 비어 무언가를 담을 수 있는 형상인지. */
export function isVessel(generator: Generator): boolean {
  const shape = foundation(generator);
  return shape.type === "coil" || shape.type === "freeform" || shape.type === "bowl" || shape.type === "wheel" || shape.type === "tray" || ((shape.type === "box" || shape.type === "cylinder") && shape.wallMm !== null);
}

/** 자유형의 점으로 옮겨 이어 만들 수 있는 형상인지. */
export function carriesOn(shape: Generator): boolean {
  if (shape.type === "box" || shape.type === "cylinder") return shape.wallMm !== null;
  if (shape.type === "tray") return shape.dividers === null;
  return shape.type === "wheel" || shape.type === "coil" || shape.type === "bowl";
}

/** 점으로 옮기면 달라지는 것. */
export const LOST: Partial<Record<Generator["type"], string>> = {
  wheel: "겉모양과 두께를 이어받습니다. 깎은 굽은 깎기 전의 바닥으로 돌아갑니다",
  coil: "겉모양과 두께를 이어받습니다. 코일 자국은 다듬은 면이 됩니다",
};

/** 입구에 맞는 뚜껑을 만들 수 있는 형상인지. 판 기물은 원이거나 각진 사각형이어야 한다. */
export function takesLid(generator: Generator): boolean {
  const shape = foundation(generator);
  if (shape.type === "coil" && shape.plan) return shape.plan.type === "ellipse" && shape.plan.widthMm === shape.plan.depthMm;
  if (shape.type === "freeform") return false;
  if (shape.type !== "tray") return isVessel(generator);
  const { plan } = shape;
  return plan.type === "ellipse" ? plan.widthMm === plan.depthMm : plan.type === "rectangle" && plan.cornerMm === 0;
}

/** 바닥이 y=0인 몸통의 높이와, 높이마다 벽 가운데까지의 거리(X 방향). */
interface Body {
  height: number;
  wallAt(y: number): number;
  /** 좌우가 다른 바닥에서 -X 쪽 벽이 +X 쪽보다 더 떨어진 거리. */
  left?: number;
}

/** 곡선이 높이 y를 지나는 곳의 반지름. */
function radiusAt(line: Point[], y: number): number {
  const points = [line[0], ...smoothSpans(line).flatMap((span) => [1, 2, 3, 4, 5, 6, 7, 8].map((i) => spanAt(span, i / 8)))];
  const above = points.findIndex((p) => p[1] >= y);
  if (above === -1) return points[points.length - 1][0];
  if (above === 0) return points[0][0];
  const [a, b] = [points[above - 1], points[above]];
  return a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0]);
}

export function bodyOf(generator: Generator): Body | null {
  const shape = foundation(generator);
  switch (shape.type) {
    case "cylinder":
    case "box": {
      const outer = (shape.type === "cylinder" ? shape.diameterMm : shape.widthMm) / 2;
      return { height: shape.heightMm, wallAt: () => outer - (shape.wallMm ?? 4) / 2 };
    }
    case "tray": {
      const { plan, heightMm, leanDeg, wallMm } = shape;
      const slope = Math.tan((leanDeg * Math.PI) / 180);
      const outer = spanX(shape)[1];
      return {
        height: heightMm,
        wallAt: (y) => (plan.type === "drawn" ? outer : planSize(plan)[0] / 2) - (heightMm - y) * slope - wallMm / 2,
      };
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
      const { path, coilMm, tipMm } = shape;
      const first = firstOf(shape) / 2;
      return {
        height: path[path.length - 1][1] - path[0][1] + first + (tipMm ?? coilMm) / 2,
        wallAt: (y) => radiusAt(path, y - first + path[0][1]),
        left: shape.plan?.type === "drawn" ? leftOf(shape.plan) : 0,
      };
    }
    case "freeform": {
            const height = extentOf(shape, 1)[1];
      const [right, left] = reachAt(shape, height / 2);
      return { height, wallAt: (y) => reachAt(shape, y)[0] - thicknessAt(shape, y) / 2, left: left - right };
    }
    case "wheel": {
      const { outer, inner, wallMm } = shape;
      return {
        height: outer[outer.length - 1][1] - outer[0][1],
        wallAt: (y) => {
          const outside = radiusAt(outer, y + outer[0][1]);
          return inner ? (outside + radiusAt(inner, y + outer[0][1])) / 2 : outside - wallMm / 2;
        },
      };
    }
    default:
      return null;
  }
}

const round = (value: number) => Math.round(value * 10) / 10;

/** 손잡이는 선택한 기물의 벽 가운데에 끝이 묻히도록 높이에 맞춰 만든다. */
/** 당겨 뽑은 손잡이처럼 가늘어진 끝의 크기. */
export const tapered = (size: number) => Math.round(size * 7.5) / 10;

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
      widthMm: 16,
      thicknessMm: 8,
      end: { widthMm: tapered(16), thicknessMm: tapered(8) },
      section: "oval",
      flareMm: 4,
    },
  };
}

/** 물대는 손잡이의 맞은편에, 끝이 입구보다 조금 높게 오도록 만든다. 낮으면 가득 채울 수 없다. */
function spoutFor(target: SceneObject | null): { transform: Transform; generator: Generator } {
  const body = (target && bodyOf(target.generator)) ?? { height: 90, wallAt: () => 0 };
  const root = body.height * 0.4;
  const start = body.wallAt(root);
  const left = start + (body.left ?? 0);
  // 배가 부른 기물에서는 가장 넓은 곳을 비껴 올라간다.
  const belly = Math.max(...[0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1].map((t) => body.wallAt(body.height * t))) - start;
  const up = body.height - root + 4;
  const out = belly + Math.max(28, up * 0.85);
  const base = Math.min(36, Math.max(18, body.height * 0.33));
  const [x, y, z] = target?.transform.position ?? [0, 0, 0];
  return {
    transform: { position: [round(x - left), round(y + root), z], rotationQuaternion: [0, 1, 0, 0] },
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

function spanOf(plan: Plan): [number, number] {
  if (plan.type !== "drawn") return [-planSize(plan)[0] / 2, planSize(plan)[0] / 2];
  const xs = plan.outline.map((p) => p[0]);
  return [Math.min(...xs), Math.max(...xs)];
}

/** 객체 자신의 축 기준 X 방향 범위. 회전은 따지지 않는다. */
export function spanX(generator: Generator): [number, number] {
  switch (generator.type) {
    case "box":
      return [-generator.widthMm / 2, generator.widthMm / 2];
    case "cylinder":
      return [-generator.diameterMm / 2, generator.diameterMm / 2];
    case "tray": {
      return spanOf(generator.plan);
    }
    case "bowl":
      return [-generator.diameterMm / 2, generator.diameterMm / 2];
    case "lid": {
      const { opening, overhangMm } = generator;
      const half = (opening.type === "round" ? opening.diameterMm : opening.widthMm) / 2 + overhangMm;
      return [-half, half];
    }
    case "coil": {
      const { path, plan } = generator;
      const outer = Math.max(...path.map((p) => p[0])) + Math.max(generator.coilMm, generator.tipMm ?? 0) / 2;
      if (!plan) return [-outer, outer];
      const grown = outer - path[0][0];
      const [from, to] = spanOf(plan);
      return [from - grown, to + grown];
    }
    case "wheel": {
      const outer = Math.max(...generator.outer.map((p) => p[0]));
      return [-outer, outer];
    }
    case "feet": {
      const half = generator.plan ? planSize(generator.plan)[0] / 2 : 0;
      return [-half, half];
    }
    case "freeform":
      return extentOf(generator, 0);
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

/** 새 파트. 손잡이와 물대는 선택한 기물에 맞추고 나머지는 기존 객체 옆에 놓는다. */
export function createShape(kind: ShapeKind | WheelKind, objects: SceneObject[], selected: SceneObject | null) {
  if (kind === "sweep") return { name: SHAPE_LABELS[kind], ...handleFor(selected) };
  if (kind === "spout") return { name: SHAPE_LABELS[kind], ...spoutFor(selected) };
  const { name, generator } =
    kind in WHEEL_TEMPLATES
      ? WHEEL_TEMPLATES[kind as WheelKind]
      : { name: SHAPE_LABELS[kind as BasicKind], generator: DEFAULTS[kind as BasicKind] };
  return { name, transform: besideAll(generator, objects), generator };
}

/** 기존 객체의 오른쪽 빈자리. */
export function besideAll(generator: Generator, objects: SceneObject[]): Transform {
  const right = Math.max(...objects.map((o) => o.transform.position[0] + spanX(o.generator)[1]));
  return at([objects.length ? Math.ceil(right + GAP_MM - spanX(generator)[0]) : 0, 0, 0]);
}

type BasicKind = Exclude<ShapeKind, "sweep" | "spout">;

const DEFAULTS: Record<BasicKind, Generator> = {
  tray: {
    type: "tray",
    plan: { type: "polygon", sides: 6, diameterMm: 100, cornerMm: 0 },
    heightMm: 80,
    leanDeg: 0,
    wallMm: 5,
    floorMm: 6,
    lipMm: 1.5,
    filletMm: 3,
    edgeMm: 1,
    dividers: null,
  },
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
    plan: null,
    path: [[38, 0], [50, 35], [46, 75], [32, 100]],
    coilMm: 9,
    tipMm: null,
    rows: [],
    baseMm: 7,
    smoothed: "none",
  },
  freeform: {
    type: "freeform",
    rings: [
      [[40.03, 0, 0], [30.02, 0, -26.49], [-0.51, 0, -33.99], [-24.03, 0, -20.5], [-33.04, 0, 0], [-24.53, 0, 20.99], [-0.51, 0, 29.99], [25.02, 0, 22.49]],
      [[61.56, 18, 0], [46.04, 18, -40.49], [-0.51, 18, -51.99], [-36.54, 18, -31.49], [-50.06, 18, 0], [-37.05, 18, 31.99], [-0.51, 18, 45.99], [38.53, 18, 33.99]],
      [[69.07, 40, 0], [51.05, 40, -45.49], [-0.51, 40, -57.99], [-40.55, 40, -34.99], [-55.56, 40, 0], [-41.55, 40, 35.49], [-0.51, 40, 50.99], [43.04, 40, 37.99]],
      [[64.06, 62, 0], [47.54, 62, -41.99], [-0.51, 62, -53.99], [-38.05, 62, -32.99], [-52.06, 62, 0], [-38.55, 62, 32.99], [-0.51, 62, 47.49], [40.03, 62, 35.49]],
      [[53.55, 78.99, 0], [39.53, 80.99, -34.99], [-0.51, 82.99, -44.99], [-31.54, 82.99, -27.49], [-43.55, 81.49, 0], [-32.04, 78.99, 27.49], [-0.51, 77.49, 39.49], [33.03, 77.49, 29.49]],
    ],
    wallMm: 6,
    rimMm: null,
    floorMm: 7,
    cornerMm: 8,
  },
};

const thrown = (
  outer: Point[],
  [wallMm, floorMm, cornerMm]: [number, number, number],
  foot: Wheel["foot"],
): Wheel => ({
  type: "wheel",
  outer,
  inner: null,
  wallMm,
  floorMm,
  cornerMm,
  foot,
  lip: { roundness: 1, tiltDeg: 0 },
});

/** 물레 기본 기형. 입술까지 잰 완성 높이와 입구 지름이 딱 떨어지게 점을 맞췄다. */
export const WHEEL_TEMPLATES = {
  wheelCup: {
    name: "컵",
    generator: thrown([[28, 0], [38, 13.69], [41.01, 46.95], [42.017, 89.983]], [4, 5, 10], {
      diameterMm: 50,
      widthMm: 5,
      heightMm: 5,
    }),
  },
  wheelBowl: {
    name: "그릇",
    generator: thrown([[31, 0], [51.9, 16.91], [68.56, 41.78], [75.315, 69.632]], [4.5, 6, 20], {
      diameterMm: 58,
      widthMm: 5,
      heightMm: 7,
    }),
  },
  wheelPlate: {
    name: "접시",
    generator: thrown([[66, 0], [85.14, 7.01], [100.56, 16.02], [110.994, 28.034]], [5, 6, 15], {
      diameterMm: 124,
      widthMm: 6,
      heightMm: 5,
    }),
  },
  wheelVase: {
    name: "화병",
    generator: thrown([[36, 0], [53.77, 39.74], [59.57, 84.44], [39.96, 139.07], [25.23, 170.86], [33.334, 198.675]], [5, 7, 12], null),
  },
};

export const WHEEL_ICONS: Record<WheelKind, IconName> = {
  wheelCup: "cup",
  wheelBowl: "bowl",
  wheelPlate: "plate",
  wheelVase: "vase",
};
