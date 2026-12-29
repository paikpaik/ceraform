//! 기물에서 석고 몰드 만들기.

use crate::lid::body;
use crate::model::{Size, RADIAL_SEGMENTS};
use crate::wheel::section_of;
use crate::{AppError, Basis};
use ceramic_domain::{Clay, Generator, Mold, MoldOutside, SceneObject};
use ceramic_geometry::{self as geo, MoldPart, TriangleMesh};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoldReport {
    pub parts: Vec<MoldPiece>,
    /// 스페어까지 채우는 흙물
    pub slip_ml: f64,
    /// 굳은 석고의 부피
    pub plaster_cm3: f64,
    /// 떠낸 기물의 목표 두께(성형 크기). 벽 두께가 한 값이 아니면 없다.
    pub wall_mm: Option<f64>,
    /// 파트가 닫혀 있고 맞물려 캐비티를 빈틈없이 둘러싸는지
    pub sound: bool,
    pub section: MoldSection,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoldPiece {
    pub name: String,
    pub size: Size,
}

/// 회전축을 지나는 단면. 점은 `[축에서의 거리, 높이]`이며 실제 몰드 치수다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoldSection {
    pub cavity: Vec<[f64; 2]>,
    pub half_width_mm: f64,
    pub height_mm: f64,
    pub floor_mm: f64,
    /// 떠낸 뒤 입구를 잘라 낼 높이
    pub trim_mm: f64,
    pub has_base: bool,
    pub keys: Vec<[f64; 2]>,
    pub key_mm: f64,
}

fn name_of(part: MoldPart) -> &'static str {
    match part {
        MoldPart::Front => "앞쪽",
        MoldPart::Back => "뒤쪽",
        MoldPart::Base => "바닥",
    }
}

/// 몰드로 뜰 몸통. 손잡이와 물대, 구멍은 떠낸 뒤에 더한다.
fn master_of(generator: &Generator) -> Result<geo::Master, AppError> {
    Ok(match body(generator).0 {
        wheel @ Generator::Wheel { .. } => section_of(wheel)?.master(),
        &Generator::Bowl {
            diameter_mm,
            height_mm,
            foot_mm,
            wall_mm,
        } => geo::bowl(diameter_mm, height_mm, foot_mm, wall_mm)?.master(),
        &Generator::Cylinder {
            diameter_mm,
            height_mm,
            ..
        } => geo::Master {
            contour: vec![[diameter_mm / 2.0, 0.0], [diameter_mm / 2.0, height_mm]],
            height: height_mm,
            recess: None,
        },
        Generator::Coil {
            path,
            coil_mm,
            base_mm,
            smoothed,
        } => geo::coil_vessel(path, *coil_mm, *base_mm, *smoothed)?.master(),
        Generator::Sculpted { .. } => {
            return Err(AppError::Invalid(
                "손으로 빚은 기물은 좌우가 달라 몰드를 만들 수 없습니다. 빚기 전으로 되돌리면 만들 수 있습니다"
                    .into(),
            ))
        }
        _ => {
            return Err(AppError::Invalid(
                "몰드는 물레 기물, 볼, 원통, 코일 기물처럼 둥근 기물로 만들 수 있습니다".into(),
            ))
        }
    })
}

fn design(generator: &Generator, mold: &Mold, clay: &Clay) -> Result<geo::Mold, AppError> {
    generator.validate()?;
    mold.validate()?;
    clay.validate()?;
    let spec = geo::MoldSpec {
        outside: match mold.outside {
            MoldOutside::Block => geo::MoldOutside::Block,
            MoldOutside::Round => geo::MoldOutside::Round,
        },
        plaster: mold.plaster_mm,
        key: mold.key_mm,
        spare: mold.spare_mm,
        spare_angle: mold.spare_deg,
        base: mold.base_part,
        draft: mold.draft_deg,
    };
    Ok(geo::mold(
        &master_of(generator)?,
        &spec,
        clay.forming_scale(),
    )?)
}

/// 화면에 보일 파트 하나. 닫은 몰드에서의 자리 그대로이며 바닥면이 y=0이다.
pub fn mold_mesh(
    generator: &Generator,
    mold: &Mold,
    clay: &Clay,
    index: usize,
) -> Result<TriangleMesh, AppError> {
    let made = design(generator, mold, clay)?;
    let part = made.parts().get(index).copied();
    let part = part.ok_or_else(|| AppError::Invalid("없는 몰드 파트입니다".into()))?;
    Ok(made.mesh(part)?)
}

/// 모든 파트를 만들어 맞물림까지 검사한다.
fn build(made: &geo::Mold) -> Result<(Vec<(MoldPart, TriangleMesh)>, bool), AppError> {
    let parts = made
        .parts()
        .into_iter()
        .map(|part| Ok((part, made.mesh(part)?)))
        .collect::<Result<Vec<_>, AppError>>()?;
    let whole = parts
        .iter()
        .all(|(_, mesh)| mesh.validate().is_ok() && mesh.shells().len() == 1);
    let meshes: Vec<_> = parts.iter().map(|(_, mesh)| mesh.clone()).collect();
    let sound = whole && made.fits(&meshes)?;
    Ok((parts, sound))
}

pub fn mold_report(
    generator: &Generator,
    mold: &Mold,
    clay: &Clay,
) -> Result<MoldReport, AppError> {
    let made = design(generator, mold, clay)?;
    let (parts, sound) = build(&made)?;
    let wall = match body(generator).0 {
        Generator::Wheel {
            inner: None,
            wall_mm,
            ..
        }
        | Generator::Bowl { wall_mm, .. }
        | Generator::Cylinder {
            wall_mm: Some(wall_mm),
            ..
        } => Some(*wall_mm),
        _ => None,
    };
    Ok(MoldReport {
        slip_ml: made.slip_volume()? / 1000.0,
        plaster_cm3: parts.iter().map(|(_, m)| m.volume()).sum::<f64>() / 1000.0,
        wall_mm: wall.map(|w| w * Basis::Forming.scale(clay)),
        parts: parts
            .iter()
            .map(|(part, mesh)| {
                let (lo, hi) = mesh.bounds().expect("파트는 비어 있지 않다");
                MoldPiece {
                    name: name_of(*part).into(),
                    size: Size {
                        width: hi[0] - lo[0],
                        height: hi[1] - lo[1],
                        depth: hi[2] - lo[2],
                    },
                }
            })
            .collect(),
        sound,
        section: MoldSection {
            half_width_mm: made.half_width,
            height_mm: made.height,
            floor_mm: made.floor,
            trim_mm: made.trim,
            has_base: made.has_base,
            keys: made.keys,
            key_mm: mold.key_mm,
            cavity: made.cavity,
        },
    })
}

/// 출력용 파트와 이름. Z축이 위이고, 모두 불러오면 닫힌 몰드가 된다.
///
/// 맞물림 검사를 통과하지 못하면 내보내지 않는다.
pub fn export_mold(
    object: &SceneObject,
    clay: &Clay,
) -> Result<Vec<(&'static str, TriangleMesh)>, AppError> {
    let mold = object
        .mold
        .as_ref()
        .ok_or_else(|| AppError::Invalid("이 기물에는 몰드가 없습니다".into()))?;
    let (parts, sound) = build(&design(&object.generator, mold, clay)?)?;
    if !sound {
        return Err(AppError::Invalid(
            "몰드 파트가 서로 맞물리지 않아 저장하지 않았습니다. 석고 두께나 키 크기를 바꿔 주세요"
                .into(),
        ));
    }
    Ok(parts
        .into_iter()
        .map(|(part, mut mesh)| {
            for p in &mut mesh.positions {
                *p = [p[0], -p[2], p[1]];
            }
            (name_of(part), mesh)
        })
        .collect())
}

const _: () = assert!(RADIAL_SEGMENTS == geo::MOLD_RADIAL);
