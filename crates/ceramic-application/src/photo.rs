//! 옆모습 사진에서 물레 기물을 만든다.

use crate::wheel::{section_of, wheel_section, WheelSection};
use crate::AppError;
use ceramic_domain::{Foot, Generator, Lip};
use ceramic_geometry::{Photo, Trace};
use serde::{Deserialize, Serialize};

/// 사진에서 실제 크기를 정할 때 쓰는, 자로 잰 치수.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Known {
    Height,
    Rim,
    Widest,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoOptions {
    /// 0에서 1. 클수록 배경과 비슷한 부분도 기물로 본다.
    pub sensitivity: f64,
    /// 기물 둘레를 고른 사각형 `[x, y, 너비, 높이]`(픽셀)
    pub crop: Option<[usize; 4]>,
    pub known: Known,
    pub value_mm: f64,
}

/// 사진에서 만든 기물의 초안.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoDraft {
    pub wheel: Generator,
    /// 사진의 픽셀을 `[반지름, 높이]`(mm)로 옮기는 행렬
    pub matrix: [f64; 6],
    pub section: WheelSection,
    /// 사용자가 알아야 할 점
    pub notes: Vec<&'static str>,
}

pub fn draft_from_photo(photo: &Photo, options: &PhotoOptions) -> Result<PhotoDraft, AppError> {
    let target = options.value_mm;
    if !(5.0..=2000.0).contains(&target) {
        return Err(AppError::Invalid(
            "실제 치수는 5mm 이상 2,000mm 이하여야 합니다".into(),
        ));
    }
    let (trace, offset) = match options.crop {
        Some(crop) => (photo.crop(crop)?.trace(options.sensitivity)?, crop),
        None => (photo.trace(options.sensitivity)?, [0; 4]),
    };
    let (scale, wheel) = sized(&trace, options.known, target)?;
    let mut matrix = trace.matrix;
    // 잘라 낸 사진의 원점을 원래 사진으로 옮긴다.
    let [x, y] = [offset[0] as f64, offset[1] as f64];
    matrix[4] -= matrix[0] * x + matrix[2] * y;
    matrix[5] -= matrix[1] * x + matrix[3] * y;

    let mut notes = Vec::new();
    if trace.cropped {
        notes.push("기물이 사진 가장자리에서 잘렸습니다. 잘린 쪽의 모양과 치수가 다를 수 있습니다");
    }
    if trace.lopsided {
        notes.push("한쪽으로 튀어나온 손잡이나 물대는 빼고 몸통만 땄습니다");
    }
    if trace.view > 0.35 {
        notes.push("많이 내려다본 사진입니다. 더 정면에서 찍으면 바닥 쪽이 정확해집니다");
    } else if trace.view > 0.0 {
        notes.push("내려다본 각도를 입구의 타원으로 재어 바로잡았습니다");
    }
    Ok(PhotoDraft {
        section: wheel_section(&wheel)?,
        matrix: matrix.map(|v| v * scale),
        wheel,
        notes,
    })
}

/// 잰 치수가 `target`이 되는 배율(mm/픽셀)과 그 크기의 기물.
fn sized(trace: &Trace, known: Known, target: f64) -> Result<(f64, Generator), AppError> {
    let tall = trace.outer.last().map_or(1.0, |p| p[1]);
    let mut scale = target / tall;
    let mut fitted = None;
    // 입술의 둥글기 때문에 점의 좌표와 잰 값이 조금 달라 몇 번 되풀이한다.
    for _ in 0..12 {
        let wheel = thrown_from(trace, scale)?;
        let section = section_of(&wheel)?;
        let now = match known {
            Known::Height => section.height(),
            Known::Rim => section.rim,
            Known::Widest => section.widest().0,
        };
        fitted = Some((scale, wheel));
        if (now - target).abs() < 0.01 {
            break;
        }
        scale *= target / now;
    }
    fitted.ok_or(AppError::Invalid("크기를 맞추지 못했습니다".into()))
}

/// 사진으로는 안쪽을 알 수 없으므로 두께는 크기에 맞는 흔한 값으로 시작한다.
fn thrown_from(trace: &Trace, scale: f64) -> Result<Generator, AppError> {
    let outer: Vec<[f64; 2]> = trace
        .outer
        .iter()
        .map(|p| p.map(|v| (v * scale * 1000.0).round() / 1000.0))
        .collect();
    let widest = 2.0 * outer.iter().map(|p| p[0]).fold(0.0, f64::max);
    let base = outer[0][0];
    let half = |v: f64| (v * 2.0).round() / 2.0;
    let build = |wall_mm: f64| Generator::Wheel {
        outer: outer.clone(),
        inner: None,
        wall_mm,
        floor_mm: half(wall_mm * 1.25),
        corner_mm: half((widest * 0.1).min(20.0)),
        // 굽의 바깥쪽은 사진에 보이는 그대로 두고 안굽만 판다.
        foot: trace.foot.map(|height| Foot {
            diameter_mm: 2.0 * base,
            width_mm: half(wall_mm * 1.2).min(base * 0.5),
            height_mm: height * scale,
        }),
        lip: Lip {
            roundness: 1.0,
            tilt_deg: 0.0,
        },
        photo: None,
    };
    let usual = half((3.0 + widest / 100.0).clamp(3.0, 8.0)).min(widest * 0.08);
    let mut last = None;
    // 좁은 목이나 굽은 벽이 두꺼우면 겹치므로 얇게 해 본다.
    for share in [1.0, 0.8, 0.6, 0.45] {
        let wheel = build(usual * share);
        wheel.validate()?;
        match section_of(&wheel) {
            Ok(_) => return Ok(wheel),
            Err(reason) => last = Some(reason),
        }
    }
    Err(last.unwrap_or(AppError::Invalid("단면을 만들지 못했습니다".into())))
}
