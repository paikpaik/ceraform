//! 기물을 흙물로 떠내는 석고 몰드의 설정. 형상은 기물에서 그때그때 만든다.

use crate::{ensure, Invalid};
use serde::{Deserialize, Serialize};

/// 치수는 모두 실제 몰드 크기다. 수축은 기물에만 적용한다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mold {
    pub outside: MoldOutside,
    /// 캐비티의 가장 넓은 곳과 바닥에서 남기는 석고 두께
    pub plaster_mm: f64,
    /// 정렬 키의 밑면 지름
    pub key_mm: f64,
    /// 입구 위에 흙물을 더 채우는 공간의 높이. 0이면 만들지 않는다.
    pub spare_mm: f64,
    /// 스페어가 위로 벌어지는 각도
    pub spare_deg: f64,
    /// 바닥이 평평한 기물에도 바닥 파트를 따로 만든다.
    pub base_part: bool,
    /// 굽 안쪽 석고의 빼기 각도
    pub draft_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoldOutside {
    Block,
    Round,
}

impl Mold {
    pub fn validate(&self) -> Result<(), Invalid> {
        ensure(
            (10.0..=300.0).contains(&self.plaster_mm),
            "석고 두께는 10mm 이상 300mm 이하여야 합니다",
        )?;
        ensure(
            (3.0..=60.0).contains(&self.key_mm),
            "정렬 키 지름은 3mm 이상 60mm 이하여야 합니다",
        )?;
        ensure(
            (0.0..=200.0).contains(&self.spare_mm),
            "스페어 높이는 0mm 이상 200mm 이하여야 합니다",
        )?;
        ensure(
            (0.0..=45.0).contains(&self.spare_deg),
            "스페어가 벌어지는 각도는 0°에서 45° 사이여야 합니다",
        )?;
        ensure(
            (0.0..=15.0).contains(&self.draft_deg),
            "빼기 각도는 0°에서 15° 사이여야 합니다",
        )
    }
}
