import { invoke } from "@tauri-apps/api/core";

export interface MeshData {
  positions: Float32Array<ArrayBuffer>;
  indices: Uint32Array<ArrayBuffer>;
}

export interface CylinderParams {
  radius: number;
  height: number;
  radialSegments: number;
  verticalSegments: number;
}

/** Rust `transfer::encode_mesh`가 만든 버퍼를 복사 없이 읽는다. */
export function decodeMesh(buffer: ArrayBuffer): MeshData {
  const [vertices, triangles] = new Uint32Array(buffer, 0, 2);
  const indexOffset = 8 + vertices * 12;
  if (buffer.byteLength !== indexOffset + triangles * 12) {
    throw new Error("메시 데이터 길이가 헤더와 맞지 않습니다");
  }
  return {
    positions: new Float32Array(buffer, 8, vertices * 3),
    indices: new Uint32Array(buffer, indexOffset, triangles * 3),
  };
}

export async function generateCylinder(params: CylinderParams): Promise<MeshData> {
  return decodeMesh(await invoke<ArrayBuffer>("generate_cylinder", { ...params }));
}
