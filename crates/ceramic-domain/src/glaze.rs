//! 유약과 시유 범위. 형상에는 영향을 주지 않는다.

use crate::{ensure, validate_name, Invalid, MAX_DIMENSION_MM};
use serde::{Deserialize, Serialize};

/// 화면이 한 번에 그리는 겹 수와 같다.
pub const MAX_COATS: usize = 4;

/// 유약 하나의 구워진 모습. 비율은 모두 0에서 1이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Glaze {
    pub name: String,
    /// `#rrggbb`
    pub color: String,
    /// 0이면 무광, 1이면 유광
    pub gloss: f64,
    /// 0이면 아래가 그대로 비치고 1이면 가린다.
    pub opacity: f64,
    /// 모서리에서 얇아져 아래가 드러나는 정도
    pub breaking: f64,
    /// 철 반점
    pub speckle: f64,
    /// 빙렬
    pub crackle: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoatArea {
    All,
    Outside,
    Inside,
}

/// 유약 한 겹. 높이는 객체의 가장 낮은 곳에서 잰다. 바닥에 닿는 면에는 언제나 입히지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Coat {
    pub glaze: Glaze,
    pub area: CoatArea,
    pub from_mm: f64,
    /// 없으면 끝까지
    pub to_mm: Option<f64>,
    /// 아래 경계에서 흘러내린 길이
    pub drip_mm: f64,
    /// 굽 안쪽이나 뚜껑 밑면에도 입히는지
    pub underside: bool,
    /// 아래 끝을 안쪽에도 적용하는지. 아니면 안쪽은 바닥까지 입힌다.
    pub level_inside: bool,
}

/// 색은 `#rrggbb`로만 적는다.
pub(crate) fn validate_color(color: &str) -> Result<(), Invalid> {
    let digits = color.strip_prefix('#').unwrap_or_default();
    ensure(
        digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()),
        "색은 #rrggbb 형식이어야 합니다",
    )
}

impl Glaze {
    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        validate_color(&self.color)?;
        let ratios = [
            self.gloss,
            self.opacity,
            self.breaking,
            self.speckle,
            self.crackle,
        ];
        ensure(
            ratios.iter().all(|v| (0.0..=1.0).contains(v)),
            "유약의 광택과 질감은 0에서 1 사이여야 합니다",
        )
    }
}

pub(crate) fn validate_coats(coats: &[Coat]) -> Result<(), Invalid> {
    ensure(
        coats.len() <= MAX_COATS,
        "유약은 네 겹까지 입힐 수 있습니다",
    )?;
    for coat in coats {
        coat.glaze.validate()?;
        let height = |v: f64| (0.0..=MAX_DIMENSION_MM).contains(&v);
        ensure(
            height(coat.from_mm) && height(coat.drip_mm) && coat.to_mm.is_none_or(height),
            "시유 높이는 0 이상이어야 합니다",
        )?;
        ensure(
            coat.to_mm.is_none_or(|to| to > coat.from_mm),
            "시유 범위의 위 끝은 아래 끝보다 높아야 합니다",
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_coats_that_cannot_be_drawn() {
        let coat = Coat {
            glaze: Glaze {
                name: "청자".into(),
                color: "#8fb5a3".into(),
                gloss: 0.9,
                opacity: 0.2,
                breaking: 0.3,
                speckle: 0.0,
                crackle: 0.5,
            },
            area: CoatArea::All,
            from_mm: 3.0,
            to_mm: None,
            drip_mm: 0.0,
            underside: false,
            level_inside: false,
        };
        let with = |change: fn(&mut Coat)| {
            let mut next = coat.clone();
            change(&mut next);
            validate_coats(&[next])
        };
        assert!(with(|_| ()).is_ok());
        assert!(with(|c| c.to_mm = Some(3.0)).is_err());
        assert!(with(|c| c.from_mm = f64::NAN).is_err());
        assert!(with(|c| c.glaze.gloss = 1.1).is_err());
        for color in ["8fb5a3", "#8fb5a", "#8fb5ag", "#한글"] {
            let mut next = coat.clone();
            next.glaze.color = color.into();
            assert!(validate_coats(&[next]).is_err(), "{color}");
        }
        assert!(validate_coats(&vec![coat; MAX_COATS + 1]).is_err());
    }
}
