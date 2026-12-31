import * as THREE from "three";
import type { MeshData } from "../../bridge/mesh";

/** 이보다 크게 꺾인 모서리는 또렷하게 남긴다. */
const CREASE = 32;
/** 문양의 비탈은 매끈하게 잇는다. 여덟모로 꺾인 벽은 여전히 또렷하다. */
const PATTERNED_CREASE = 44;

/**
 * 곡면은 매끈하게, 꺾인 모서리는 또렷하게 보이는 형상.
 * 모서리에서 법선을 나누려고 삼각형마다 정점을 따로 둔다.
 */
export function creasedGeometry(
  { positions, indices, areas }: MeshData,
  patterned = false,
): THREE.BufferGeometry {
  const crease = Math.cos(THREE.MathUtils.degToRad(patterned ? PATTERNED_CREASE : CREASE));
  const corners = indices.length;
  const faces = corners / 3;
  const weighted = new Float32Array(corners); // 넓이에 비례하는 면 법선
  const unit = new Float32Array(corners);
  // 모서리 각까지 곱해야 네모를 어느 대각선으로 나눴는지가 음영에 줄로 드러나지 않는다.
  const angle = new Float32Array(corners);
  const count = new Uint32Array(positions.length / 3 + 1);
  for (let f = 0; f < faces; f++) {
    const [a, b, c] = [indices[3 * f] * 3, indices[3 * f + 1] * 3, indices[3 * f + 2] * 3];
    const ux = positions[b] - positions[a];
    const uy = positions[b + 1] - positions[a + 1];
    const uz = positions[b + 2] - positions[a + 2];
    const vx = positions[c] - positions[a];
    const vy = positions[c + 1] - positions[a + 1];
    const vz = positions[c + 2] - positions[a + 2];
    const n = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    const length = Math.hypot(n[0], n[1], n[2]) || 1;
    for (let k = 0; k < 3; k++) {
      weighted[3 * f + k] = n[k];
      unit[3 * f + k] = n[k] / length;
      count[indices[3 * f + k] + 1]++;
    }
    const [ab, ac] = [Math.hypot(ux, uy, uz), Math.hypot(vx, vy, vz)];
    const bend = (dot: number) => Math.atan2(length, dot);
    const atA = ux * vx + uy * vy + uz * vz;
    angle[3 * f] = bend(atA);
    angle[3 * f + 1] = bend(ab * ab - atA);
    angle[3 * f + 2] = bend(ac * ac - atA);
  }
  for (let v = 1; v < count.length; v++) count[v] += count[v - 1];
  const next = count.slice();
  const around = new Uint32Array(corners);
  for (let i = 0; i < corners; i++) around[next[indices[i]]++] = i;

  const position = new Float32Array(corners * 3);
  const normal = new Float32Array(corners * 3);
  // 윤곽선은 모서리에서 벌어지지 않게 정점마다 하나뿐인 방향으로 부풀린다.
  const outward = new Float32Array(corners * 3);
  for (let i = 0; i < corners; i++) {
    const v = indices[i];
    const f = Math.floor(i / 3);
    for (let k = 0; k < 3; k++) position[3 * i + k] = positions[3 * v + k];
    for (let at = count[v]; at < count[v + 1]; at++) {
      const corner = around[at];
      const g = Math.floor(corner / 3);
      const same =
        unit[3 * f] * unit[3 * g] + unit[3 * f + 1] * unit[3 * g + 1] + unit[3 * f + 2] * unit[3 * g + 2] > crease;
      for (let k = 0; k < 3; k++) {
        const pull = weighted[3 * g + k] * angle[corner];
        if (same) normal[3 * i + k] += pull;
        outward[3 * i + k] += pull;
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setAttribute("normal", new THREE.BufferAttribute(normal, 3));
  geometry.setAttribute("outward", new THREE.BufferAttribute(outward, 3));
  geometry.normalizeNormals();
  if (areas) {
    const { edge } = glazeAttributes(positions, indices, areas);
    const [edges, regions] = [new Float32Array(corners * 2), new Float32Array(corners * 3)];
    for (let i = 0; i < corners; i++) {
      edges[2 * i] = edge[2 * indices[i]];
      edges[2 * i + 1] = edge[2 * indices[i] + 1];
      // 안과 밖의 경계가 또렷하도록 삼각형마다 하나로 정한다.
      const area = areas[Math.floor(i / 3)];
      if (area) regions[3 * i + area - 1] = 1;
    }
    geometry.setAttribute("edge", new THREE.BufferAttribute(edges, 2));
    geometry.setAttribute("region", new THREE.BufferAttribute(regions, 3));
  }
  return geometry;
}

/** 모서리나 구석의 영향이 미치는 거리. */
export const EDGE_MM = [1.6, 2.5];
const FAR = 5;

const ramp = (value: number, from: number, to: number) => {
  const t = Math.min(1, Math.max(0, (value - from) / (to - from)));
  return t * t * (3 - 2 * t);
};

/**
 * 유약이 얇아지거나 고이는 정도와 자리.
 * edge는 [볼록한 모서리, 오목한 구석]까지의 거리(mm)로, 덜 휜 곳은 그만큼 멀다고 본다. 정점이 성긴 면에서도
 * 모서리 둘레만 달라지도록 휜 정도가 아니라 거리를 넘긴다. region은 [안, 굽 안쪽, 바닥] 비율이다.
 */
function glazeAttributes(positions: Float32Array, indices: Uint32Array, areas: Uint8Array) {
  const count = positions.length / 3;
  const normal = new Float32Array(count * 3);
  const region = new Float32Array(count * 3);
  const faces = new Uint16Array(count);
  const at = (v: number, w: number, k: number) => positions[3 * v + k] - positions[3 * w + k];
  for (let i = 0; i < indices.length; i += 3) {
    const [a, b, c] = [indices[i], indices[i + 1], indices[i + 2]];
    const n = [
      at(b, a, 1) * at(c, a, 2) - at(b, a, 2) * at(c, a, 1),
      at(b, a, 2) * at(c, a, 0) - at(b, a, 0) * at(c, a, 2),
      at(b, a, 0) * at(c, a, 1) - at(b, a, 1) * at(c, a, 0),
    ];
    const area = areas[i / 3];
    for (const v of [a, b, c]) {
      for (let k = 0; k < 3; k++) normal[3 * v + k] += n[k];
      faces[v]++;
      if (area) region[3 * v + area - 1]++;
    }
  }
  for (let v = 0; v < count; v++) {
    const length = Math.hypot(normal[3 * v], normal[3 * v + 1], normal[3 * v + 2]) || 1;
    for (let k = 0; k < 3; k++) {
      normal[3 * v + k] /= length;
      region[3 * v + k] /= faces[v] || 1;
    }
  }
  const [most, least] = [new Float32Array(count), new Float32Array(count)];
  for (let i = 0; i < indices.length; i++) {
    const v = indices[i];
    const w = indices[i % 3 === 2 ? i - 2 : i + 1];
    const d = [at(v, w, 0), at(v, w, 1), at(v, w, 2)];
    // 아주 짧은 변은 잰 값이 튀므로 0.2mm로 본다.
    const square = Math.max(0.04, d[0] ** 2 + d[1] ** 2 + d[2] ** 2);
    const seen = (p: number, sign: number) => {
      const k = (2 * sign * (normal[3 * p] * d[0] + normal[3 * p + 1] * d[1] + normal[3 * p + 2] * d[2])) / square;
      most[p] = Math.max(most[p], k);
      least[p] = Math.min(least[p], k);
    };
    seen(v, 1);
    seen(w, -1);
  }
  const edge = new Float32Array(count * 2).fill(FAR);
  for (let v = 0; v < count; v++) {
    const [convex, concave] = [ramp(most[v], 0.24, 0.5), ramp(-least[v], 0.05, 0.3)];
    if (convex > 0) edge[2 * v] = (1 - convex) * EDGE_MM[0];
    if (concave > 0) edge[2 * v + 1] = (1 - concave) * EDGE_MM[1];
  }
  for (let changed = true, round = 0; changed && round < 16; round++) {
    changed = false;
    for (let i = 0; i < indices.length; i++) {
      const v = indices[i];
      const w = indices[i % 3 === 2 ? i - 2 : i + 1];
      const [thin, pool] = [Math.min(edge[2 * v], edge[2 * w]), Math.min(edge[2 * v + 1], edge[2 * w + 1])];
      if (thin >= EDGE_MM[0] && pool >= EDGE_MM[1]) continue;
      const length = Math.hypot(at(v, w, 0), at(v, w, 1), at(v, w, 2));
      for (let k = 0; k < 2; k++) {
        const [a, b] = [2 * v + k, 2 * w + k];
        const reach = Math.min(edge[a], edge[b]);
        if (reach >= EDGE_MM[k] || Math.max(edge[a], edge[b]) <= reach + length + 1e-3) continue;
        edge[edge[a] > edge[b] ? a : b] = reach + length;
        changed = true;
      }
    }
  }
  return { edge, region };
}

/** 조각하는 형상. 움직인 정점만 고칠 수 있게 Rust와 같은 정점 번호를 지킨다. */
export function sculptGeometry({ positions, indices, areas }: MeshData): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.computeVertexNormals();
  geometry.setAttribute("outward", geometry.getAttribute("normal"));
  if (areas) {
    const { edge, region } = glazeAttributes(positions, indices, areas);
    geometry.setAttribute("edge", new THREE.BufferAttribute(edge, 2));
    geometry.setAttribute("region", new THREE.BufferAttribute(region, 3));
  }
  return geometry;
}

/** 고른 객체를 두르는, 화면에서 굵기가 일정한 윤곽선. */
export function outlineMaterial(color: number) {
  return new THREE.ShaderMaterial({
    side: THREE.BackSide,
    stencilWrite: true,
    stencilRef: 1,
    stencilFunc: THREE.NotEqualStencilFunc,
    uniforms: { color: { value: new THREE.Color(color) }, size: { value: new THREE.Vector2(1, 1) } },
    vertexShader: /* glsl */ `
      attribute vec3 outward;
      uniform vec2 size;
      void main() {
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        vec2 along = (projectionMatrix * vec4(normalMatrix * outward, 0.0)).xy * size;
        gl_Position.xy += along / max(length(along), 1e-6) * 4.0 / size * gl_Position.w;
      }`,
    fragmentShader: /* glsl */ `
      uniform vec3 color;
      void main() {
        gl_FragColor = vec4(color, 1.0);
        #include <colorspace_fragment>
      }`,
  });
}

/** 작업대. 한 칸 10mm, 굵은 선 50mm이며 가장자리로 갈수록 흐려진다. */
export function createGrid(): THREE.LineSegments {
  const [reach, cell, step] = [250, 10, 10];
  const points: number[] = [];
  const colors: number[] = [];
  const ink = new THREE.Color(0x5d6b85);
  const put = (x: number, z: number, strength: number) => {
    points.push(x, 0, z);
    const fade = Math.max(0, 1 - Math.hypot(x, z) / reach);
    colors.push(ink.r, ink.g, ink.b, strength * fade);
  };
  for (let at = -reach; at <= reach; at += cell) {
    const strength = at === 0 ? 0.75 : at % 50 === 0 ? 0.5 : 0.22;
    for (let t = -reach; t < reach; t += step) {
      put(at, t, strength);
      put(at, t + step, strength);
      put(t, at, strength);
      put(t + step, at, strength);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
  geometry.setAttribute("color", new THREE.Float32BufferAttribute(colors, 4));
  return new THREE.LineSegments(
    geometry,
    new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false }),
  );
}
