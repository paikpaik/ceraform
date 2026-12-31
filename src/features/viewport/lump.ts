import * as THREE from "three";
import { mergeVertices } from "three/addons/utils/BufferGeometryUtils.js";
import type { MeshData } from "../../bridge/mesh";

/** 바닥이 눌리는 정도. */
const SETTLED = 0.9;

/** 작업대에 내려놓은 흙덩이. 바닥이 y=0이다. */
export function lumpMesh(diameterMm: number): MeshData {
  const ball = new THREE.IcosahedronGeometry(diameterMm / 2, 12);
  ball.deleteAttribute("normal");
  ball.deleteAttribute("uv");
  const merged = mergeVertices(ball);
  const from = merged.getAttribute("position");
  const positions = new Float32Array(from.count * 3);
  for (let i = 0; i < from.count; i++) {
    const y = from.getY(i) + (diameterMm / 2) * SETTLED;
    positions.set([from.getX(i), Math.max(0, y), from.getZ(i)], i * 3);
  }
  return { positions, indices: new Uint32Array(merged.getIndex()!.array) };
}
