use crate::IoError;
use base64::{engine::general_purpose::STANDARD, Engine};
use ceramic_domain::SculptMesh;
use serde::{Deserialize, Serialize};

/// 프로젝트 파일에 담는 조각 메시. 리틀 엔디언 값을 이어 붙여 base64로 적는다.
#[derive(Serialize, Deserialize)]
pub(crate) struct StoredMesh {
    /// `[x, y, z]` f32
    positions: String,
    /// 삼각형마다 정점 번호 u32 세 개
    indices: String,
}

impl From<&SculptMesh> for StoredMesh {
    fn from(mesh: &SculptMesh) -> Self {
        let positions: Vec<u8> = mesh
            .positions()
            .flatten()
            .flat_map(f32::to_le_bytes)
            .collect();
        let indices: Vec<u8> = mesh
            .indices()
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        Self {
            positions: STANDARD.encode(positions),
            indices: STANDARD.encode(indices),
        }
    }
}

impl StoredMesh {
    /// 형식만 확인한다. 닫힌 형상인지는 프로젝트를 열 때 검사한다.
    pub fn restore(self, id: String) -> Result<SculptMesh, IoError> {
        let positions: Vec<_> = triples(&self.positions)?
            .into_iter()
            .map(|t| t.map(f32::from_le_bytes))
            .collect();
        let indices = triples(&self.indices)?
            .into_iter()
            .map(|t| t.map(u32::from_le_bytes))
            .collect();
        Ok(SculptMesh::new(id, &positions, indices))
    }
}

fn triples(text: &str) -> Result<Vec<[[u8; 4]; 3]>, IoError> {
    let bytes = STANDARD.decode(text).map_err(|_| IoError::BrokenMesh)?;
    let (values, []) = bytes.as_chunks::<4>() else {
        return Err(IoError::BrokenMesh);
    };
    let (triples, []) = values.as_chunks::<3>() else {
        return Err(IoError::BrokenMesh);
    };
    Ok(triples.to_vec())
}
