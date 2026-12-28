export interface MeshData {
  positions: Float32Array<ArrayBuffer>;
  indices: Uint32Array<ArrayBuffer>;
}

/** 움직인 정점의 번호와 새 위치. */
export interface MovedVertices {
  vertices: Uint32Array<ArrayBuffer>;
  positions: Float32Array<ArrayBuffer>;
}

/** Rust `transfer::encode_moved`가 만든 버퍼를 읽는다. */
export function decodeMoved(buffer: ArrayBuffer): MovedVertices {
  const [count] = new Uint32Array(buffer, 0, 1);
  return {
    vertices: new Uint32Array(buffer, 4, count),
    positions: new Float32Array(buffer, 4 + count * 4, count * 3),
  };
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
