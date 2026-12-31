import * as THREE from "three";
import type { Generator, Touch, Transform, Vec3 } from "../../bridge/model";
import { skinOf, type Frame, type Grip, type Rings, type Span } from "../freeform/freeform";

/** 자유형 기물 위에 그려 끌어 옮기는 점과 고리. */
export interface Cage {
  /** 기물이 든 객체. */
  id: string;
  /** 합친 객체 안의 파트면 바깥에서부터의 배치. */
  within: Transform[];
  rings: Rings;
  grip: Grip;
  edges: Frame["edges"];
  /** 함께 끌리는 묶음. */
  span: Span;
  /** 손맛을 준 기물이면 그 전체 형상과 손맛. */
  touch: { generator: Generator; touch: Touch } | null;
}

/** 선의 끝점과 점마다 옮겨 가는 거리. */
export interface Drift {
  ends: number[];
  dots: number[];
}

const COBALT = 0x2450b8;
/** 점을 누른 것으로 보는 화면 거리. */
const REACH_PX = 13;
/** 점이 기물에 이만큼 묻혀 보여도 앞에 있는 것으로 본다. */
const SUNK_MM = 2.5;

// 겉면에 놓인 선과 점이 기물에 반쯤 묻히지 않게 깊이만 눈 쪽으로 당긴다.
const LIFTED = /* glsl */ `
  vec4 seen = modelViewMatrix * vec4(position, 1.0);
  gl_Position = projectionMatrix * seen;
  vec4 lifted = projectionMatrix * (seen + vec4(0.0, 0.0, ${SUNK_MM.toFixed(1)}, 0.0));
  gl_Position.z = lifted.z / lifted.w * gl_Position.w;`;

const uniforms = (opacity: number) => ({
  color: { value: new THREE.Color(COBALT) },
  opacity: { value: opacity },
  ratio: { value: 1 },
});

function lineMaterial(opacity: number, front: boolean) {
  return new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    depthTest: front,
    uniforms: uniforms(opacity),
    vertexShader: `attribute float strength; varying float s; void main() { s = strength; ${LIFTED} }`,
    fragmentShader: /* glsl */ `
      uniform vec3 color; uniform float opacity; varying float s;
      void main() {
        gl_FragColor = vec4(color, opacity * s);
        #include <colorspace_fragment>
      }`,
  });
}

function dotMaterial(opacity: number, front: boolean) {
  return new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    depthTest: front,
    uniforms: uniforms(opacity),
    vertexShader: `
      attribute float strength; uniform float ratio; varying float s;
      void main() { s = strength; ${LIFTED} gl_PointSize = (s > 1.5 ? 15.0 : s > 0.5 ? 13.0 : 9.0) * ratio; }`,
    fragmentShader: /* glsl */ `
      uniform vec3 color; uniform float opacity; uniform float ratio; varying float s;
      void main() {
        float size = (s > 1.5 ? 15.0 : s > 0.5 ? 13.0 : 9.0);
        float away = length(gl_PointCoord - 0.5) * size;
        float edge = size * 0.5;
        float inside = 1.0 - smoothstep(edge - 1.0, edge, away);
        // 고른 점은 흰 테를 두른 코발트, 나머지는 코발트 테를 두른 흰 점이다.
        float rim = smoothstep(edge - 2.8, edge - 2.0, away);
        float ink = s > 1.5 ? 1.0 - rim : rim;
        gl_FragColor = vec4(mix(vec3(1.0), color, ink), inside * opacity);
        #include <colorspace_fragment>
      }`,
  });
}

/** 고리와 세로줄을 짧은 선분으로 나눈 끝점과, 선마다의 진하기. */
function trace(cage: Cage) {
  const { grip, span } = cage;
  const { around, upward, levels, uprights } = skinOf(cage);
  const [ends, strengths]: [number[], number[]] = [[], []];
  const draw = (points: Vec3[], closed: boolean, strength: number, sharp: number[]) => {
    for (let i = 0; i < points.length - (closed ? 0 : 1); i++) {
      ends.push(...points[i], ...points[(i + 1) % points.length]);
      // 날이 선 곳은 또렷하게 긋는다.
      strengths.push(Math.max(strength, sharp[i]), Math.max(strength, sharp[(i + 1) % points.length]));
    }
  };
  upward.forEach((points, j) => draw(points, false, span === "rib" && j === grip.point ? 1 : 0.3, uprights[j]));
  around.forEach((points, i) => draw(points, true, i === grip.ring && span !== "rib" ? 1 : 0.45, levels[i]));
  return { ends, strengths };
}

const placeOf = (within: Transform[]) =>
  within.reduce(
    (matrix, { position, rotationQuaternion }) =>
      matrix.multiply(
        new THREE.Matrix4().compose(
          new THREE.Vector3(...position),
          new THREE.Quaternion(...rotationQuaternion),
          new THREE.Vector3(1, 1, 1),
        ),
      ),
    new THREE.Matrix4(),
  );

/** 점과 선이 손맛 때문에 옮겨 가는 거리. `carry`는 객체 기준의 점을 옮긴다. */
export async function driftOf(cage: Cage, carry: (points: Vec3[]) => Promise<Vec3[]>): Promise<Drift> {
  const { ends } = trace(cage);
  const flat = [...ends, ...cage.rings.flat(2)];
  const place = placeOf(cage.within);
  const back = place.clone().invert();
  const points = Array.from({ length: flat.length / 3 }, (_, i) => new THREE.Vector3(...flat.slice(3 * i, 3 * i + 3)));
  const carried = await carry(points.map((p) => p.clone().applyMatrix4(place).toArray()));
  const gaps = carried.flatMap((p, i) => new THREE.Vector3(...p).applyMatrix4(back).sub(points[i]).toArray());
  return { ends: gaps.slice(0, ends.length), dots: gaps.slice(ends.length) };
}

/** 점의 수가 바뀐 직후에는 옮긴 거리를 새로 잴 때까지 제자리에 둔다. */
const moved = (flat: number[], gaps: number[] | undefined) =>
  gaps?.length === flat.length ? flat.map((v, i) => v + gaps[i]) : flat;

export function createCage(scene: THREE.Scene, ratio: number) {
  const group = new THREE.Group();
  group.matrixAutoUpdate = false;
  group.visible = false;
  const lines = new THREE.BufferGeometry();
  const dots = new THREE.BufferGeometry();
  // 기물에 가린 쪽은 옅게 비친다.
  const layers = [
    new THREE.LineSegments(lines, lineMaterial(0.16, false)),
    new THREE.Points(dots, dotMaterial(0.22, false)),
    new THREE.LineSegments(lines, lineMaterial(1, true)),
    new THREE.Points(dots, dotMaterial(1, true)),
  ];
  layers.forEach((layer, i) => {
    layer.renderOrder = 2 + i;
    layer.frustumCulled = false;
    layer.material.uniforms.ratio.value = ratio;
    group.add(layer);
  });
  scene.add(group);
  let cage: Cage | null = null;
  let drift: Drift | null = null;
  const seen = (ring: number, point: number): Vec3 => {
    const at = 3 * (ring * cage!.rings[0].length + point);
    const { array } = dots.getAttribute("position");
    return [array[at], array[at + 1], array[at + 2]];
  };

  const world = (point: Vec3) => new THREE.Vector3(...point).applyMatrix4(group.matrix);

  return {
    group,
    get current() {
      return cage;
    },
    set(next: Cage | null) {
      cage = next;
      group.visible = next !== null;
      if (!next) return;
      const { rings, grip, span } = next;
      const { ends, strengths } = trace(next);
      lines.setAttribute("position", new THREE.Float32BufferAttribute(moved(ends, drift?.ends), 3));
      lines.setAttribute("strength", new THREE.Float32BufferAttribute(strengths, 1));
      const state = rings.flatMap((ring, i) =>
        ring.map((_, j) => {
          if (span === "rib") return j === grip.point ? 2 : 0;
          return i !== grip.ring ? 0 : span === "ring" || j === grip.point ? 2 : 1;
        }),
      );
      dots.setAttribute("position", new THREE.Float32BufferAttribute(moved(rings.flat(2), drift?.dots), 3));
      dots.setAttribute("strength", new THREE.Float32BufferAttribute(state, 1));
    },
    drift(next: Drift | null) {
      drift = next;
      this.set(cage);
    },
    seen: ({ ring, point }: Grip) => seen(ring, point!),
    /** 기물이 놓인 자리에 맞춘다. */
    place(mesh: THREE.Mesh | undefined) {
      group.visible = cage !== null && mesh !== undefined;
      if (!cage || !mesh) return;
      mesh.updateMatrixWorld();
      group.matrix.copy(mesh.matrixWorld);
      group.matrix.multiply(placeOf(cage.within));
      group.updateMatrixWorld(true);
    },
    world,
    local: (point: THREE.Vector3) => point.clone().applyMatrix4(group.matrix.clone().invert()),
    /** 커서 가까이에 보이는 점. 기물에 가린 점은 잡지 않는다. at은 화면 좌표(-1에서 1)다. */
    pick(at: THREE.Vector2, size: { width: number; height: number }, camera: THREE.Camera, solids: THREE.Object3D[]): Grip | null {
      if (!cage || !group.visible) return null;
      const found = cage.rings
        .flatMap((ring, i) =>
          ring.map((_, j) => {
            const spot = world(seen(i, j)).project(camera);
            const away = Math.hypot(((spot.x - at.x) * size.width) / 2, ((spot.y - at.y) * size.height) / 2);
            return { ring: i, point: j, spot, away };
          }),
        )
        .filter(({ away, spot }) => away <= REACH_PX && Math.abs(spot.z) <= 1)
        .sort((a, b) => a.away - b.away);
      const ray = new THREE.Raycaster();
      for (const { ring, point, spot } of found) {
        ray.setFromCamera(new THREE.Vector2(spot.x, spot.y), camera);
        const depth = world(seen(ring, point)).sub(ray.ray.origin).dot(ray.ray.direction);
        const hit = ray.intersectObjects(solids, false)[0];
        if (!hit || hit.distance > depth - SUNK_MM) return { ring, point };
      }
      return null;
    },
    dispose() {
      lines.dispose();
      dots.dispose();
      layers.forEach((layer) => layer.material.dispose());
    },
  };
}
