use crate::{ensure, Invalid, MAX_DIMENSION_MM};
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};

const MAX_BYTES: usize = 8 * 1024 * 1024;

/// 살아 있는 사진. JSON에는 ID만 쓰고, 읽을 때 여기에서 실제 사진을 찾는다.
static LIVE: LazyLock<Mutex<HashMap<String, Weak<Data>>>> = LazyLock::new(Default::default);

/// 단면 뒤에 깔고 비교하는 사진.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub image: PhotoImage,
    /// 사진의 픽셀 `(x, y)`를 `[반지름, 높이]`(mm)로 옮기는 행렬 `[a, b, c, d, e, f]`.
    /// 반지름 = ax + cy + e, 높이 = bx + dy + f
    pub matrix: [f64; 6],
}

impl Photo {
    pub(crate) fn validate(&self) -> Result<(), Invalid> {
        let [a, b, c, d, ..] = self.matrix;
        ensure(
            self.matrix
                .iter()
                .all(|v| v.abs() <= 100.0 * MAX_DIMENSION_MM)
                && (a * d - b * c).abs() > 1e-12,
            "사진의 위치가 올바르지 않습니다",
        )
    }
}

/// 바뀌지 않는 JPEG. 크기가 커서 화면과 주고받는 JSON에는 ID만 넣고,
/// 프로젝트 파일에는 `ceramic-io`가 내용을 따로 담는다.
#[derive(Debug, Clone)]
pub struct PhotoImage(Arc<Data>);

#[derive(Debug)]
struct Data {
    id: String,
    jpeg: Vec<u8>,
}

fn live() -> MutexGuard<'static, HashMap<String, Weak<Data>>> {
    LIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PhotoImage {
    pub fn new(id: String, jpeg: Vec<u8>) -> Result<Self, Invalid> {
        ensure(
            jpeg.starts_with(&[0xff, 0xd8, 0xff]) && jpeg.len() <= MAX_BYTES,
            "사진 형식이 올바르지 않습니다",
        )?;
        let data = Arc::new(Data { id, jpeg });
        let mut live = live();
        live.retain(|_, image| image.strong_count() > 0);
        live.insert(data.id.clone(), Arc::downgrade(&data));
        Ok(Self(data))
    }

    pub fn find(id: &str) -> Option<Self> {
        live().get(id).and_then(Weak::upgrade).map(Self)
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }

    pub fn jpeg(&self) -> &[u8] {
        &self.0.jpeg
    }
}

impl PartialEq for PhotoImage {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Serialize for PhotoImage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.id)
    }
}

impl<'de> Deserialize<'de> for PhotoImage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        Self::find(&id).ok_or_else(|| D::Error::custom("사진을 찾을 수 없습니다"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_holds_only_the_id_of_a_living_photo() {
        assert!(PhotoImage::new("photo-x".into(), b"<svg>".to_vec()).is_err());
        let image = PhotoImage::new("photo-a".into(), vec![0xff, 0xd8, 0xff, 1]).unwrap();
        let json = serde_json::to_string(&image).unwrap();
        assert_eq!(json, r#""photo-a""#);
        let same: PhotoImage = serde_json::from_str(&json).unwrap();
        assert_eq!(same.jpeg(), image.jpeg());
        drop((image, same));
        assert!(serde_json::from_str::<PhotoImage>(&json).is_err());
    }
}
