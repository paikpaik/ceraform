import type { Cut, Dividers, Plan, Point, Tray } from "../../bridge/model";

const round = (value: number) => Math.round(value * 10) / 10;

/** 판을 휘어 두르는 벽인지. 아니면 변마다 한 장씩 잘라 모서리에서 맞댄다. */
export const isBent = (plan: Plan) => plan.type === "ellipse" || plan.cornerMm > 0;

/** 입구 바깥 둘레의 크기 [너비, 깊이]. */
export function planSize(plan: Plan): [number, number] {
  switch (plan.type) {
    case "rectangle":
    case "ellipse":
      return [plan.widthMm, plan.depthMm];
    case "polygon":
    case "drawn": {
      const points = cornersOf(plan);
      const span = (axis: 0 | 1) => {
        const values = points.map((p) => p[axis]);
        return Math.round((Math.max(...values) - Math.min(...values)) * 1000) / 1000;
      };
      return [span(0), span(1)];
    }
  }
}

/** 둥글리기 전의 꼭짓점. 타원은 여덟 점으로 어림한다. */
export function cornersOf(plan: Plan): Point[] {
  switch (plan.type) {
    case "drawn":
      return plan.outline;
    case "rectangle": {
      const [x, z] = [plan.widthMm / 2, plan.depthMm / 2];
      return [[-x, -z], [x, -z], [x, z], [-x, z]];
    }
    case "polygon": {
      const half = Math.PI / plan.sides;
      const far = plan.diameterMm / 2 / Math.cos(half);
      return Array.from({ length: plan.sides }, (_, i): Point => {
        const angle = Math.PI / 2 + half + 2 * half * i;
        return [far * Math.cos(angle), far * Math.sin(angle)];
      });
    }
    case "ellipse": {
      const far = 1 / Math.cos(Math.PI / 8);
      return Array.from({ length: 8 }, (_, i): Point => {
        const angle = (Math.PI / 4) * (i + 0.5);
        return [(plan.widthMm / 2) * far * Math.cos(angle), (plan.depthMm / 2) * far * Math.sin(angle)];
      });
    }
  }
}

/** 크기와 둥글기를 되도록 지키며 바닥 모양을 바꾼다. */
export function reshape(plan: Plan, type: Plan["type"]): Plan {
  if (plan.type === type) return plan;
  const [widthMm, depthMm] = planSize(plan).map(round);
  const small = Math.min(widthMm, depthMm);
  const cornerMm = plan.type === "ellipse" ? round(small * 0.2) : plan.cornerMm;
  switch (type) {
    case "rectangle":
      return { type, widthMm, depthMm, cornerMm: Math.min(cornerMm, Math.floor(small / 2)) };
    case "ellipse":
      return { type, widthMm, depthMm };
    case "polygon":
      return { type, sides: 6, diameterMm: small, cornerMm: Math.min(cornerMm, Math.floor(small / 4)) };
    case "drawn":
      return {
        type,
        outline: cornersOf(plan).map(([x, z]): Point => [Math.round(x), Math.round(z)]),
        cornerMm: plan.type === "ellipse" ? Math.round(small / 2) : cornerMm,
      };
  }
}

/** 칸막이 위로 벽이 남도록 하는 가장 높은 값. */
const highest = (tray: Tray) => Math.floor((tray.heightMm - tray.lipMm - 1) * 10) / 10;

/** 두께나 높이를 바꾸면 거기에 매인 값도 들어맞게 고친다. */
export function settle(before: Tray, after: Tray): Tray {
  const next = { ...after };
  const half = Math.floor(after.wallMm * 50) / 100;
  if (after.wallMm !== before.wallMm) {
    // 반원으로 둥글린 입구는 두께가 바뀌어도 반원으로 둔다.
    const full = before.lipMm >= before.wallMm / 2 - 0.01;
    next.lipMm = full && after.lipMm === before.lipMm ? half : Math.min(after.lipMm, half);
  }
  const { dividers } = next;
  if (dividers && dividers === before.dividers && dividers.heightMm > highest(next)) {
    next.dividers = { ...dividers, heightMm: highest(next) };
  }
  return next;
}

/** 칸을 나누는 방향. 값은 칸막이가 뻗는 각도다. */
export const ACROSS = 0;
export const ALONG = 90;

const normalOf = ({ angleDeg }: Pick<Cut, "angleDeg">): Point => {
  const angle = (angleDeg * Math.PI) / 180;
  return [Math.sin(angle), Math.cos(angle)];
};
/** 점이 칸막이 방향으로 가운데에서 떨어진 거리. */
export const distanceAt = (cut: Pick<Cut, "angleDeg">, [x, z]: Point) => {
  const [nx, nz] = normalOf(cut);
  return x * nx + z * nz;
};

/** 이 기물에 어울리는 높이와 두께의 칸막이. 아직 나눈 칸은 없다. */
export function dividersFor(tray: Tray): Dividers {
  const lowest = tray.floorMm + tray.filletMm + tray.lipMm + 2;
  return {
    heightMm: Math.min(highest(tray), Math.max(lowest, Math.round(tray.heightMm * 0.78))),
    thicknessMm: tray.wallMm,
    cornerMm: Math.max(tray.filletMm + 4, 8),
    cuts: [],
  };
}

export const withCuts = (tray: Tray, cuts: Cut[]): Tray => ({
  ...tray,
  dividers: cuts.length ? { ...(tray.dividers ?? dividersFor(tray)), cuts } : null,
});

export const LAYOUTS = [1, 2, 3, 4] as const;

/** 자주 쓰는 칸 배치. 셋이면 앞이 넓은 한 칸, 뒤가 두 칸이다. */
export function layoutCuts(tray: Tray, cells: (typeof LAYOUTS)[number]): Cut[] {
  const back = -Math.round(planSize(tray.plan)[1] * 0.07);
  const middle = (cell: number): Cut => ({ cell, angleDeg: ALONG, atMm: 0 });
  return {
    1: [],
    2: [middle(0)],
    3: [{ cell: 0, angleDeg: ACROSS, atMm: back }, middle(0)],
    4: [{ cell: 0, angleDeg: ACROSS, atMm: 0 }, middle(0), middle(1)],
  }[cells];
}

/** 칸 하나를 가운데에서 나눈다. */
export function splitCell(tray: Tray, cell: number, outline: Point[], angleDeg: number): Tray {
  const far = outline.map((p) => distanceAt({ angleDeg }, p));
  const atMm = Math.round((Math.min(...far) + Math.max(...far)) / 2);
  return withCuts(tray, [...(tray.dividers?.cuts ?? []), { cell, angleDeg, atMm }]);
}

/** 칸막이를 빼고, 그 칸막이가 만든 칸을 나눴던 다음 칸막이들은 합쳐진 칸으로 옮긴다. */
export function withoutCut(cuts: Cut[], index: number): Cut[] {
  const [gone, made] = [cuts[index].cell, index + 1];
  return cuts
    .filter((_, i) => i !== index)
    .map((cut, i) => {
      if (i < index || cut.cell < made) return cut;
      return { ...cut, cell: cut.cell === made ? gone : cut.cell - 1 };
    });
}
