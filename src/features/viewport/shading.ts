import * as THREE from "three";
import type { MeshData } from "../../bridge/mesh";

/** 이보다 크게 꺾인 모서리는 또렷하게 남긴다. */
const CREASE = Math.cos(THREE.MathUtils.degToRad(32));

/**
 * 곡면은 매끈하게, 꺾인 모서리는 또렷하게 보이는 형상.
 * 모서리에서 법선을 나누려고 삼각형마다 정점을 따로 둔다.
 */
export function creasedGeometry({ positions, indices }: MeshData): THREE.BufferGeometry {
  const corners = indices.length;
  const faces = corners / 3;
  // 넓이에 비례하는 면 법선과 그 단위 벡터
  const weighted = new Float32Array(corners);
  const unit = new Float32Array(corners);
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
  }
  for (let v = 1; v < count.length; v++) count[v] += count[v - 1];
  const next = count.slice();
  const around = new Uint32Array(corners);
  for (let i = 0; i < corners; i++) around[next[indices[i]]++] = Math.floor(i / 3);

  const position = new Float32Array(corners * 3);
  const normal = new Float32Array(corners * 3);
  // 윤곽선은 모서리에서 벌어지지 않게 정점마다 하나뿐인 방향으로 부풀린다.
  const outward = new Float32Array(corners * 3);
  for (let i = 0; i < corners; i++) {
    const v = indices[i];
    const f = Math.floor(i / 3);
    for (let k = 0; k < 3; k++) position[3 * i + k] = positions[3 * v + k];
    for (let at = count[v]; at < count[v + 1]; at++) {
      const g = around[at];
      const same =
        unit[3 * f] * unit[3 * g] + unit[3 * f + 1] * unit[3 * g + 1] + unit[3 * f + 2] * unit[3 * g + 2] > CREASE;
      for (let k = 0; k < 3; k++) {
        if (same) normal[3 * i + k] += weighted[3 * g + k];
        outward[3 * i + k] += weighted[3 * g + k];
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setAttribute("normal", new THREE.BufferAttribute(normal, 3));
  geometry.setAttribute("outward", new THREE.BufferAttribute(outward, 3));
  geometry.normalizeNormals();
  return geometry;
}

/** 조각하는 형상. 움직인 정점만 고칠 수 있게 Rust와 같은 정점 번호를 지킨다. */
export function sculptGeometry({ positions, indices }: MeshData): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.computeVertexNormals();
  geometry.setAttribute("outward", geometry.getAttribute("normal"));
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
