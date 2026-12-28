use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};

/// 정점을 나누어 담는 단위. 획마다 바뀐 묶음만 새로 저장해 실행 취소 기록이 커지지 않게 한다.
const CHUNK: usize = 256;

/// 살아 있는 조각 메시. JSON에는 ID만 쓰고, 읽을 때 여기에서 실제 메시를 찾는다.
static LIVE: LazyLock<Mutex<HashMap<String, Weak<Data>>>> = LazyLock::new(Default::default);

/// 손으로 빚은 뒤에는 바뀌지 않는 메시. 고치면 새 ID를 가진 메시가 된다.
///
/// 파라미터로 다시 만들 수 없는 유일한 형상이다. 크기가 커서 화면과 주고받는 JSON에는 ID만 넣고,
/// 프로젝트 파일에는 `ceramic-io`가 내용을 따로 담는다.
#[derive(Debug, Clone)]
pub struct SculptMesh(Arc<Data>);

#[derive(Debug)]
struct Data {
    id: String,
    positions: Vec<Arc<[[f32; 3]]>>,
    indices: Arc<[[u32; 3]]>,
}

fn live() -> MutexGuard<'static, HashMap<String, Weak<Data>>> {
    LIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SculptMesh {
    pub fn new(id: String, positions: &[[f32; 3]], indices: Vec<[u32; 3]>) -> Self {
        let positions = positions.chunks(CHUNK).map(Arc::from).collect();
        Self::register(Data {
            id,
            positions,
            indices: indices.into(),
        })
    }

    /// 정점만 옮긴 새 메시. 바뀌지 않은 부분은 메모리를 함께 쓴다.
    pub fn moved(&self, id: String, positions: &[[f32; 3]]) -> Self {
        let positions = positions
            .chunks(CHUNK)
            .enumerate()
            .map(|(i, new)| match self.0.positions.get(i) {
                Some(old) if **old == *new => old.clone(),
                _ => Arc::from(new),
            })
            .collect();
        Self::register(Data {
            id,
            positions,
            indices: self.0.indices.clone(),
        })
    }

    fn register(data: Data) -> Self {
        let data = Arc::new(data);
        let mut live = live();
        live.retain(|_, mesh| mesh.strong_count() > 0);
        live.insert(data.id.clone(), Arc::downgrade(&data));
        Self(data)
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }

    pub fn positions(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.0
            .positions
            .iter()
            .flat_map(|chunk| chunk.iter().copied())
    }

    pub fn indices(&self) -> &[[u32; 3]] {
        &self.0.indices
    }
}

impl PartialEq for SculptMesh {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Serialize for SculptMesh {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.id)
    }
}

impl<'de> Deserialize<'de> for SculptMesh {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        live()
            .get(&id)
            .and_then(Weak::upgrade)
            .map(Self)
            .ok_or_else(|| D::Error::custom("조각한 메시를 찾을 수 없습니다"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_holds_only_the_id_of_a_living_mesh() {
        let points: Vec<_> = (0..1000).map(|i| [i as f32, 0.0, 0.0]).collect();
        let mesh = SculptMesh::new("test-a".into(), &points, vec![[0, 1, 2]]);
        let json = serde_json::to_string(&mesh).unwrap();
        assert_eq!(json, r#""test-a""#);
        let same: SculptMesh = serde_json::from_str(&json).unwrap();
        assert!(Arc::ptr_eq(&mesh.0, &same.0));

        let mut next = points.clone();
        next[300][1] = 5.0;
        let moved = mesh.moved("test-b".into(), &next);
        assert!(moved.positions().eq(next));
        // 300번 정점이 든 두 번째 묶음만 새로 만든다.
        let shared = |i: usize| Arc::ptr_eq(&mesh.0.positions[i], &moved.0.positions[i]);
        assert_eq!([0, 1, 2, 3].map(shared), [true, false, true, true]);

        drop((mesh, same));
        assert!(serde_json::from_str::<SculptMesh>(&json).is_err());
    }
}
