use ceramic_geometry::TriangleMesh;

/// 리틀 엔디언 `[정점 수 u32][삼각형 수 u32][위치 f32 x3...][인덱스 u32 x3...]`.
///
/// 모든 필드가 4바이트라서 프런트엔드가 복사 없이 TypedArray로 읽을 수 있다.
pub fn encode_mesh(mesh: &TriangleMesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + 12 * (mesh.positions.len() + mesh.indices.len()));
    out.extend((mesh.positions.len() as u32).to_le_bytes());
    out.extend((mesh.indices.len() as u32).to_le_bytes());
    for v in mesh.positions.iter().flatten() {
        out.extend((*v as f32).to_le_bytes());
    }
    for i in mesh.indices.iter().flatten() {
        out.extend(i.to_le_bytes());
    }
    out
}

/// 움직인 정점만 담는다. `[개수 u32][정점 번호 u32...][위치 f32 x3...]`
pub fn encode_moved(positions: &[[f64; 3]], moved: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 16 * moved.len());
    out.extend((moved.len() as u32).to_le_bytes());
    for v in moved {
        out.extend(v.to_le_bytes());
    }
    for v in moved.iter().flat_map(|&v| positions[v as usize]) {
        out.extend((v as f32).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_header_positions_and_indices() {
        let mesh = TriangleMesh {
            positions: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.5]],
            indices: vec![[0, 1, 2]],
        };
        let bytes = encode_mesh(&mesh);
        let word = |i: usize| <[u8; 4]>::try_from(&bytes[i * 4..i * 4 + 4]).unwrap();
        assert_eq!(bytes.len(), 8 + 36 + 12);
        assert_eq!(u32::from_le_bytes(word(0)), 3);
        assert_eq!(u32::from_le_bytes(word(1)), 1);
        assert_eq!(f32::from_le_bytes(word(10)), 9.5);
        assert_eq!(u32::from_le_bytes(word(13)), 2);
    }
}
