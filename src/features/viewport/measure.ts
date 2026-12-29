import * as THREE from "three";

/** 누른 자리. */
export interface Hit {
  mesh: THREE.Mesh;
  /** 장면 기준. */
  point: THREE.Vector3;
  /** 객체 자신의 축 기준. */
  normal: THREE.Vector3;
}

export interface MeasuredPoint {
  /** 바닥에서 잰 높이. */
  heightMm: number;
  /** 표면에 수직으로 잰 두께. 맞은편 면이 없으면 null. */
  wallMm: number | null;
}

/** 잰 값. 모두 완성 크기다. */
export interface Measured {
  points: MeasuredPoint[];
  /** 두 점을 골랐을 때. */
  distance: { directMm: number; levelMm: number; riseMm: number } | null;
}

/** 형상이 그대로인 동안 객체를 따라 움직이는 점. */
interface Mark {
  mesh: THREE.Mesh;
  point: THREE.Vector3;
  across: THREE.Vector3 | null;
}

const SKIN_MM = 0.01;
const both = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });

/** 표면에서 살 속으로 곧장 들어가 처음 만나는 맞은편 면. 장면 기준. */
export function acrossWall({ mesh, point, normal }: Hit): THREE.Vector3 | null {
  const solid = new THREE.Mesh(mesh.geometry, both);
  mesh.updateMatrixWorld();
  solid.matrixWorld.copy(mesh.matrixWorld);
  const inward = normal.clone().transformDirection(mesh.matrixWorld).negate();
  const ray = new THREE.Raycaster(point.clone().addScaledVector(inward, SKIN_MM), inward);
  return ray.intersectObject(solid, false).find(({ distance }) => distance > SKIN_MM)?.point ?? null;
}

const SVG = "http://www.w3.org/2000/svg";
/** 숫자 글자가 차지하는 크기의 절반(px). */
const LABEL_HALF = { width: 30, height: 5 };
const label = (mm: number) => `${mm.toFixed(1)} mm`;

/** 자로 재듯 표면의 두 점을 고르고, 잰 자리를 화면 위에 그린다. */
export function createMeasure(container: HTMLElement, onChange: (measured: Measured | null) => void) {
  const svg = document.createElementNS(SVG, "svg");
  svg.classList.add("measure-marks");
  svg.setAttribute("aria-hidden", "true");
  container.appendChild(svg);
  let marks: Mark[] = [];
  let hovered: THREE.Vector3 | null = null;

  const world = (mark: Mark, local: THREE.Vector3) => {
    mark.mesh.updateMatrixWorld();
    return mark.mesh.localToWorld(local.clone());
  };
  const report = () => {
    if (!marks.length) return onChange(null);
    const at = marks.map((mark) => world(mark, mark.point));
    const [a, b] = at;
    onChange({
      points: marks.map((mark, i) => ({
        heightMm: at[i].y,
        wallMm: mark.across && world(mark, mark.across).distanceTo(at[i]),
      })),
      distance: b
        ? { directMm: a.distanceTo(b), levelMm: Math.hypot(a.x - b.x, a.z - b.z), riseMm: Math.abs(a.y - b.y) }
        : null,
    });
  };
  const clear = () => {
    if (!marks.length) return;
    marks = [];
    report();
  };

  return {
    /** 세 번째 점부터는 새로 잰다. 빈 곳을 누르면 지운다. */
    press(hit: Hit | null) {
      if (!hit) return clear();
      const across = acrossWall(hit);
      const mark = {
        mesh: hit.mesh,
        point: hit.mesh.worldToLocal(hit.point.clone()),
        across: across && hit.mesh.worldToLocal(across),
      };
      marks = marks.length === 1 ? [marks[0], mark] : [mark];
      report();
    },
    hover(hit: Hit | null) {
      hovered = hit?.point ?? null;
    },
    clear() {
      hovered = null;
      clear();
    },
    /** 모양이 바뀌거나 사라진 객체에서 잰 값은 더 맞지 않는다. */
    forget(mesh: THREE.Mesh) {
      if (marks.some((mark) => mark.mesh === mesh)) clear();
    },
    /** 객체를 옮긴 뒤 다시 잰다. */
    refresh() {
      if (marks.length) report();
    },
    draw(camera: THREE.Camera) {
      const { clientWidth: width, clientHeight: height } = container;
      const shapes: SVGElement[] = [];
      const put = (name: string, className: string, attributes: Record<string, number>, text?: string) => {
        const element = document.createElementNS(SVG, name);
        element.setAttribute("class", className);
        for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value.toFixed(1));
        if (text) element.textContent = text;
        shapes.push(element);
      };
      const spot = (point: THREE.Vector3) => {
        const { x, y, z } = point.clone().project(camera);
        return { x: ((x + 1) / 2) * width, y: ((1 - y) / 2) * height, seen: Math.abs(z) <= 1 };
      };
      const line = (className: string, from: THREE.Vector3, to: THREE.Vector3) => {
        const [a, b] = [spot(from), spot(to)];
        if (!a.seen || !b.seen) return null;
        // 어두운 유약 위에서도 보이게 흰 선을 먼저 깐다.
        for (const layer of ["under", className]) put("line", layer, { x1: a.x, y1: a.y, x2: b.x, y2: b.y });
        return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, slope: Math.atan2(b.y - a.y, b.x - a.x) };
      };
      const at = marks.map((mark) => world(mark, mark.point));
      marks.forEach((mark, i) => {
        const across = mark.across && world(mark, mark.across);
        if (!across) return;
        const middle = line("wall", at[i], across);
        if (middle && marks.length === 1 && !hovered) {
          put("text", "", { x: middle.x, y: middle.y - 12 }, `두께 ${label(across.distanceTo(at[0]))}`);
        }
      });
      const end = at[1] ?? (at.length ? hovered : null);
      if (end) {
        const middle = line(at[1] ? "span" : "span loose", at[0], end);
        if (middle) {
          // 기울기와 상관없이 숫자가 선에 닿지 않을 만큼 위쪽으로 비켜 놓는다.
          const [sin, cos] = [Math.sin(middle.slope), Math.cos(middle.slope)];
          const away = Math.abs(sin) * LABEL_HALF.width + Math.abs(cos) * LABEL_HALF.height + 6;
          const side = cos < 0 ? -1 : 1;
          const [x, y] = [middle.x + side * sin * away, middle.y - side * cos * away];
          put("text", "", { x, y: y + LABEL_HALF.height }, label(at[0].distanceTo(end)));
        }
      }
      for (const point of hovered && at.length < 2 ? [...at, hovered] : at) {
        const { x, y, seen } = spot(point);
        if (seen) put("circle", "", { cx: x, cy: y, r: 4 });
      }
      svg.replaceChildren(...shapes);
    },
    dispose: () => svg.remove(),
  };
}
