//! 손맛. 반듯한 형상을 손으로 만든 것처럼 흐트러뜨리는 값이고, 0이면 반듯하다.

use crate::{ensure, Invalid};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Touch {
    /// 벽이 안팎으로 휘는 거리
    pub sway_mm: f64,
    /// 입구의 가장 높은 곳과 낮은 곳의 차이
    pub rim_mm: f64,
    /// 코일 줄이 들쭉날쭉한 정도. 0에서 1. 코일 기물에만 듣는다.
    #[serde(default)]
    pub coil: f64,
    /// 바꾸면 같은 세기로 다른 모양이 나온다.
    pub seed: u32,
}

impl Touch {
    pub fn is_still(&self) -> bool {
        self.sway_mm == 0.0 && self.rim_mm == 0.0 && self.coil == 0.0
    }

    pub(crate) fn validate(&self) -> Result<(), Invalid> {
        ensure(
            (0.0..=50.0).contains(&self.sway_mm) && (0.0..=50.0).contains(&self.rim_mm),
            "벽 휘어짐과 입구 높낮이는 0mm 이상 50mm 이하여야 합니다",
        )?;
        ensure(
            (0.0..=1.0).contains(&self.coil),
            "코일의 들쭉날쭉함은 0에서 1 사이여야 합니다",
        )
    }
}
