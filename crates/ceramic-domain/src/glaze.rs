//! 유약과 시유 범위. 형상에는 영향을 주지 않는다.

use crate::{ensure, validate_name, Invalid, MAX_DIMENSION_MM};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 화면이 한 번에 그리는 겹 수와 같다.
pub const MAX_COATS: usize = 4;
const MAX_INGREDIENTS: usize = 30;
const MAX_SAMPLES: usize = 30;

/// 배합 계산이 아는 산화물. 화면의 몰 질량 표와 짝을 이룬다.
const OXIDES: [&str; 21] = [
    "SiO2", "Al2O3", "B2O3", "Li2O", "Na2O", "K2O", "CaO", "MgO", "SrO", "BaO", "ZnO", "P2O5",
    "TiO2", "ZrO2", "SnO2", "Fe2O3", "MnO", "CoO", "CuO", "NiO", "Cr2O3",
];

/// 유약의 이름과, 배합이나 직접 정한 모습 가운데 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Glaze {
    pub name: String,
    #[serde(flatten)]
    pub makeup: Makeup,
}

/// 형식 버전 6의 유약에는 배합이 없어 `Plain`으로 읽힌다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Makeup {
    /// 배합과 소성에서 모습을 계산하는 유약
    Mixed {
        recipe: Recipe,
        #[serde(default)]
        samples: Vec<Sample>,
    },
    Plain(Look),
}

/// 직접 정한 구워진 모습. 비율은 모두 0에서 1이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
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

/// 기본 배합은 합을 100으로 보고, 첨가는 그 100에 더하는 양이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub base: Vec<Ingredient>,
    pub additions: Vec<Ingredient>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ingredient {
    /// 고른 당시의 분석값. 원료 목록이 바뀌어도 저장한 배합은 그대로다.
    pub material: Material,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    /// 산화물의 무게 비율(%). 100에서 모자란 만큼은 굽는 동안 날아간다.
    pub oxides: BTreeMap<String, f64>,
    /// 분석값의 출처
    #[serde(default)]
    pub note: String,
}

/// 실제로 구운 시편. 같은 소성의 색을 맞추는 데 쓴다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// 굽기 전 유약 두께
    pub thickness_mm: f64,
    pub color: String,
    /// 시편의 유약 없는 흙 색
    pub clay_color: String,
    pub firing: Firing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Firing {
    pub name: String,
    pub peak_c: f64,
    pub atmosphere: Atmosphere,
    /// 최고 온도를 유지하는 시간
    pub hold_minutes: f64,
    pub cooling: Cooling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Atmosphere {
    Oxidation,
    Neutral,
    LightReduction,
    Reduction,
    HeavyReduction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cooling {
    Fast,
    Normal,
    Slow,
}

/// 유약 층의 두께를 정하는 방법. 두께는 굽기 전에 잰 값이다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Layer {
    Dip {
        specific_gravity: f64,
        seconds: f64,
        times: u32,
    },
    Measured {
        thickness_mm: f64,
    },
}

impl Default for Layer {
    /// 흔히 쓰는 농도에 세 번 세는 동안 한 번
    fn default() -> Self {
        Self::Dip {
            specific_gravity: 1.45,
            seconds: 3.0,
            times: 1,
        }
    }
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
    /// 배합으로 만든 유약의 두께
    #[serde(default)]
    pub layer: Layer,
}

/// 색은 `#rrggbb`로만 적는다.
pub(crate) fn validate_color(color: &str) -> Result<(), Invalid> {
    let digits = color.strip_prefix('#').unwrap_or_default();
    ensure(
        digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()),
        "색은 #rrggbb 형식이어야 합니다",
    )
}

impl Look {
    fn validate(&self) -> Result<(), Invalid> {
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

impl Glaze {
    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        match &self.makeup {
            Makeup::Plain(look) => look.validate(),
            Makeup::Mixed { recipe, samples } => {
                recipe.validate()?;
                ensure(
                    samples.len() <= MAX_SAMPLES,
                    "시편은 30개까지 남길 수 있습니다",
                )?;
                samples.iter().try_for_each(Sample::validate)
            }
        }
    }
}

impl Recipe {
    fn validate(&self) -> Result<(), Invalid> {
        ensure(
            self.base.len() <= MAX_INGREDIENTS && self.additions.len() <= MAX_INGREDIENTS,
            "원료는 30가지까지 넣을 수 있습니다",
        )?;
        for Ingredient { material, amount } in self.base.iter().chain(&self.additions) {
            material.validate()?;
            ensure(
                (0.0..=100_000.0).contains(amount),
                "원료의 양은 0 이상이어야 합니다",
            )?;
        }
        ensure(
            self.base.iter().any(|item| item.amount > 0.0),
            "기본 배합에 원료가 하나는 있어야 합니다",
        )
    }
}

impl Material {
    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        ensure(
            self.note.chars().count() <= 200,
            "분석값의 출처는 200자 이하여야 합니다",
        )?;
        for (oxide, value) in &self.oxides {
            ensure(
                OXIDES.contains(&oxide.as_str()),
                &format!("{oxide}은(는) 계산할 수 없는 산화물입니다"),
            )?;
            ensure(
                (0.0..=100.0).contains(value),
                "산화물 비율은 0%에서 100% 사이여야 합니다",
            )?;
        }
        // 분석표의 반올림 오차는 받아들인다.
        ensure(
            self.oxides.values().sum::<f64>() <= 101.0,
            "산화물 비율의 합이 100%를 넘습니다",
        )
    }
}

impl Sample {
    fn validate(&self) -> Result<(), Invalid> {
        ensure(
            self.thickness_mm > 0.0 && self.thickness_mm <= 20.0,
            "시편의 유약 두께는 0보다 크고 20mm 이하여야 합니다",
        )?;
        validate_color(&self.color)?;
        validate_color(&self.clay_color)?;
        self.firing.validate()
    }
}

impl Firing {
    pub fn example() -> Self {
        Self {
            name: "1250℃ 환원".into(),
            peak_c: 1250.0,
            atmosphere: Atmosphere::Reduction,
            hold_minutes: 30.0,
            cooling: Cooling::Normal,
        }
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        ensure(
            (1000.0..=1300.0).contains(&self.peak_c),
            "소성 온도는 1000℃에서 1300℃ 사이여야 합니다",
        )?;
        ensure(
            (0.0..=1440.0).contains(&self.hold_minutes),
            "유지 시간은 0분에서 24시간 사이여야 합니다",
        )
    }
}

impl Layer {
    fn validate(&self) -> Result<(), Invalid> {
        match *self {
            Self::Dip {
                specific_gravity,
                seconds,
                times,
            } => {
                ensure(
                    (1.05..=1.8).contains(&specific_gravity),
                    "유약의 비중은 1.05에서 1.8 사이여야 합니다",
                )?;
                ensure(
                    seconds > 0.0 && seconds <= 600.0 && (1..=10).contains(&times),
                    "담그는 시간은 600초, 횟수는 10번까지입니다",
                )
            }
            Self::Measured { thickness_mm } => ensure(
                thickness_mm > 0.0 && thickness_mm <= 20.0,
                "유약 두께는 0보다 크고 20mm 이하여야 합니다",
            ),
        }
    }
}

pub(crate) fn validate_coats(coats: &[Coat]) -> Result<(), Invalid> {
    ensure(
        coats.len() <= MAX_COATS,
        "유약은 네 겹까지 입힐 수 있습니다",
    )?;
    for coat in coats {
        coat.glaze.validate()?;
        coat.layer.validate()?;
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

    /// 버전 6에서 저장한 모양
    const PLAIN: &str = r##"{"glaze":{"name":"청자","color":"#8fb5a3","gloss":0.9,"opacity":0.2,
        "breaking":0.3,"speckle":0,"crackle":0.5},"area":"all","fromMm":3,"toMm":null,"dripMm":0,
        "underside":false,"levelInside":false}"##;
    const MIXED: &str = r##"{"glaze":{"name":"배합","recipe":{"base":[{"material":{"name":"장석",
        "oxides":{"SiO2":64.76,"Al2O3":18.32,"K2O":16.92},"note":""},"amount":100.0}],"additions":[]},
        "samples":[{"thicknessMm":0.8,"color":"#8fb5a3","clayColor":"#eeeae1","firing":{"name":"가마",
        "peakC":1250.0,"atmosphere":"lightReduction","holdMinutes":30.0,"cooling":"slow"}}]},
        "area":"all","fromMm":3.0,"toMm":null,"dripMm":0.0,"underside":false,"levelInside":false,
        "layer":{"type":"measured","thicknessMm":0.8}}"##;

    fn coat(json: &str) -> Coat {
        serde_json::from_str(json).unwrap()
    }

    fn check(json: &str, change: impl Fn(&mut Coat)) -> Result<(), Invalid> {
        let mut next = coat(json);
        change(&mut next);
        validate_coats(&[next])
    }

    fn look(coat: &mut Coat) -> &mut Look {
        match &mut coat.glaze.makeup {
            Makeup::Plain(look) => look,
            Makeup::Mixed { .. } => panic!("배합이 아니어야 한다"),
        }
    }

    fn recipe(coat: &mut Coat) -> &mut Recipe {
        match &mut coat.glaze.makeup {
            Makeup::Mixed { recipe, .. } => recipe,
            Makeup::Plain(_) => panic!("배합이어야 한다"),
        }
    }

    #[test]
    fn reads_version_6_glaze_as_plain_with_usual_layer() {
        let old = coat(PLAIN);
        assert!(matches!(&old.glaze.makeup, Makeup::Plain(look) if look.crackle == 0.5));
        assert_eq!(old.layer, Layer::default());
    }

    #[test]
    fn mixed_glaze_uses_documented_json_shape() {
        let value: serde_json::Value = serde_json::from_str(MIXED).unwrap();
        assert_eq!(serde_json::to_value(coat(MIXED)).unwrap(), value);
    }

    #[test]
    fn rejects_coats_that_cannot_be_drawn() {
        assert!(check(PLAIN, |_| ()).is_ok());
        assert!(check(PLAIN, |c| c.to_mm = Some(3.0)).is_err());
        assert!(check(PLAIN, |c| c.from_mm = f64::NAN).is_err());
        assert!(check(PLAIN, |c| look(c).gloss = 1.1).is_err());
        for color in ["8fb5a3", "#8fb5a", "#8fb5ag", "#한글"] {
            assert!(
                check(PLAIN, |c| look(c).color = color.into()).is_err(),
                "{color}"
            );
        }
        assert!(validate_coats(&vec![coat(PLAIN); MAX_COATS + 1]).is_err());
    }

    #[test]
    fn rejects_recipes_that_cannot_be_calculated() {
        assert!(check(MIXED, |_| ()).is_ok());
        assert!(check(MIXED, |c| recipe(c).base.clear()).is_err());
        assert!(check(MIXED, |c| recipe(c).base[0].amount = 0.0).is_err());
        assert!(check(MIXED, |c| recipe(c).base[0].amount = f64::NAN).is_err());
        let oxide = |name: &'static str, value: f64| {
            check(MIXED, move |c| {
                let oxides = &mut recipe(c).base[0].material.oxides;
                oxides.insert(name.into(), value);
            })
        };
        assert!(oxide("CaO", 0.5).is_ok());
        assert!(oxide("CaO", 30.0).is_err());
        assert!(oxide("PbO", 0.1).is_err());
        let dip = |specific_gravity| Layer::Dip {
            specific_gravity,
            seconds: 3.0,
            times: 1,
        };
        assert!(check(MIXED, |c| c.layer = dip(1.4)).is_ok());
        assert!(check(MIXED, |c| c.layer = dip(1.0)).is_err());
    }

    #[test]
    fn firing_stays_inside_the_range_the_app_knows() {
        let at = |peak_c| {
            Firing {
                peak_c,
                ..Firing::example()
            }
            .validate()
        };
        assert!(at(1000.0).is_ok() && at(1300.0).is_ok());
        assert!(at(999.0).is_err() && at(1301.0).is_err() && at(f64::NAN).is_err());
    }
}
