import * as THREE from "three";
import type { Transform, Vec3 } from "../../bridge/model";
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
      const { around, upward, levels, uprights } = skinOf(next);
      const [ends, strengths]: [number[], number[]] = [[], []];
      const trace = (points: Vec3[], closed: boolean, strength: number, sharp: number[]) => {
        for (let i = 0; i < points.length - (closed ? 0 : 1); i++) {
          ends.push(...points[i], ...points[(i + 1) % points.length]);
          // 날이 선 곳은 또렷하게 긋는다.
          strengths.push(Math.max(strength, sharp[i]), Math.max(strength, sharp[(i + 1) % points.length]));
        }
      };
      upward.forEach((points, j) => trace(points, false, span === "rib" && j === grip.point ? 1 : 0.3, uprights[j]));
      around.forEach((points, i) => trace(points, true, i === grip.ring && span !== "rib" ? 1 : 0.45, levels[i]));
      lines.setAttribute("position", new THREE.Float32BufferAttribute(ends, 3));
      lines.setAttribute("strength", new THREE.Float32BufferAttribute(strengths, 1));
      const state = rings.flatMap((ring, i) =>
        ring.map((_, j) => {
          if (span === "rib") return j === grip.point ? 2 : 0;
          return i !== grip.ring ? 0 : span === "ring" || j === grip.point ? 2 : 1;
        }),
      );
      dots.setAttribute("position", new THREE.Float32BufferAttribute(rings.flat(2), 3));
      dots.setAttribute("strength", new THREE.Float32BufferAttribute(state, 1));
    },
    /** 기물이 놓인 자리에 맞춘다. */
    place(mesh: THREE.Mesh | undefined) {
      group.visible = cage !== null && mesh !== undefined;
      if (!cage || !mesh) return;
      mesh.updateMatrixWorld();
      group.matrix.copy(mesh.matrixWorld);
      for (const { position, rotationQuaternion } of cage.within) {
        group.matrix.multiply(
          new THREE.Matrix4().compose(
            new THREE.Vector3(...position),
            new THREE.Quaternion(...rotationQuaternion),
            new THREE.Vector3(1, 1, 1),
          ),
        );
      }
      group.updateMatrixWorld(true);
    },
    world,
    local: (point: THREE.Vector3) => point.clone().applyMatrix4(group.matrix.clone().invert()),
    /** 커서 가까이에 보이는 점. 기물에 가린 점은 잡지 않는다. at은 화면 좌표(-1에서 1)다. */
    pick(at: THREE.Vector2, size: { width: number; height: number }, camera: THREE.Camera, solids: THREE.Object3D[]): Grip | null {
      if (!cage || !group.visible) return null;
      const found = cage.rings
        .flatMap((ring, i) =>
          ring.map((p, j) => {
            const seen = world(p).project(camera);
            const away = Math.hypot(((seen.x - at.x) * size.width) / 2, ((seen.y - at.y) * size.height) / 2);
            return { ring: i, point: j, seen, away };
          }),
        )
        .filter(({ away, seen }) => away <= REACH_PX && Math.abs(seen.z) <= 1)
        .sort((a, b) => a.away - b.away);
      const ray = new THREE.Raycaster();
      for (const { ring, point, seen } of found) {
        ray.setFromCamera(new THREE.Vector2(seen.x, seen.y), camera);
        const depth = world(cage.rings[ring][point]).sub(ray.ray.origin).dot(ray.ray.direction);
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
