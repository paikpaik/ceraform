//! 표면 문양까지 새긴 형상.

use crate::join::placed;
use crate::lid::body;
use crate::model::{build_mesh, inspect, size_of, Inspection};
use crate::sculpt::{check_mesh, ShapeCheck};
use crate::AppError;
use ceramic_domain::{
    Clay, Generator, Motif, Opening, Pattern, SceneObject, Texture, TextureLay, TextureSide,
    Transform,
};
use ceramic_geometry::{self as geo, Area, Canvas, Ground, Textured, TriangleMesh};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

type Recent = VecDeque<(Generator, Vec<Texture>, Arc<Textured>)>;

/// 검사, 표시, 측정할 때마다 다시 새기지 않도록 최근 결과를 남긴다.
static RECENT: Mutex<Recent> = Mutex::new(VecDeque::new());
const MAX_RECENT: usize = 4;

/// 문양까지 새긴 메시.
pub fn build_surface(
    generator: &Generator,
    textures: &[Texture],
) -> Result<TriangleMesh, AppError> {
    if textures.is_empty() {
        return build_mesh(generator);
    }
    Ok(textured(generator, textures)?.mesh.clone())
}

/// `build_surface`와, 유약을 입힐 때 쓰는 삼각형마다의 구분.
pub fn build_glazed(
    generator: &Generator,
    textures: &[Texture],
) -> Result<(TriangleMesh, Vec<Area>), AppError> {
    let mesh = build_mesh(generator)?;
    let (pot, placement) = body(generator);
    let areas = if std::ptr::eq(pot, generator) {
        geo::areas(&mesh, &mesh)
    } else {
        geo::areas(&mesh, &placed(build_mesh(pot)?, &placement))
    };
    if textures.is_empty() {
        return Ok((mesh, areas));
    }
    // 새긴 골 안에서 다시 가리면 안팎이 흔들리므로 매끈한 형상에서 나눈 것을 물려받는다.
    let made = textured(generator, textures)?;
    let areas = made.parents.iter().map(|&t| areas[t as usize]).collect();
    Ok((made.mesh.clone(), areas))
}

/// 크기와 부피는 문양까지, 용량과 준비할 점토는 매끈한 형상으로 잰다.
pub fn inspect_object(object: &SceneObject, clay: &Clay) -> Result<Inspection, AppError> {
    let plain = inspect(&object.generator, clay)?;
    if object.textures.is_empty() {
        return Ok(plain);
    }
    let made = textured(&object.generator, &object.textures)?;
    let k = clay.forming_scale();
    let volume = made.mesh.volume() / 1000.0;
    Ok(Inspection {
        finished: size_of(&made.mesh, 1.0),
        forming: size_of(&made.mesh, k),
        finished_volume_cm3: volume,
        forming_volume_cm3: volume * k.powi(3),
        ..plain
    })
}

pub fn check_object(object: &SceneObject) -> Result<ShapeCheck, AppError> {
    check_mesh(&build_surface(&object.generator, &object.textures)?)
}

fn textured(generator: &Generator, textures: &[Texture]) -> Result<Arc<Textured>, AppError> {
    let recent = || RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, _, made)) = recent()
        .iter()
        .find(|(g, t, _)| t == textures && g == generator)
    {
        return Ok(made.clone());
    }
    let made = Arc::new(compute(generator, textures)?);
    let mut recent = recent();
    recent.push_front((generator.clone(), textures.to_vec(), made.clone()));
    recent.truncate(MAX_RECENT);
    Ok(made)
}

fn compute(generator: &Generator, textures: &[Texture]) -> Result<Textured, AppError> {
    let (plain, axis) = origin(generator);
    let canvas = canvas(plain)?;
    // 무늬는 몸통의 축을 기준으로 놓이므로 그 축에 맞춰 놓고 새긴다.
    let to_axis = axis.inverse();
    let build = |generator: &Generator, at: &Transform| -> Result<TriangleMesh, AppError> {
        Ok(placed(build_mesh(generator)?, &to_axis.compose(at)))
    };
    let mesh = build(generator, &Transform::IDENTITY)?;
    let (pot, at) = body(generator);
    let surface = build(pot, &at)?;
    // 조각한 기물은 조각하기 전의 형상에서 손잡이였던 곳을 가려낸다.
    let before = match pot {
        Generator::Sculpted { source, .. } if matches!(**source, Generator::Boolean { .. }) => {
            let (inner, within) = body(source);
            Some((build(source, &at)?, build(inner, &at.compose(&within))?))
        }
        _ => None,
    };
    let shape = build_mesh(plain)?;
    let ground = Ground {
        body: &surface,
        shape: &shape,
        before: before.as_ref().map(|(all, body)| (all, body)),
    };
    let pictures: Vec<_> = textures
        .iter()
        .map(|t| match &t.pattern {
            Pattern::Stamp { motif, .. } => motif.pressure().unwrap_or_default(),
            _ => Vec::new(),
        })
        .collect();
    let specs: Vec<_> = textures
        .iter()
        .zip(&pictures)
        .map(|(t, picture)| to_spec(t, picture))
        .collect();
    let mut made = geo::texture(&mesh, &ground, canvas, &specs)?;
    made.mesh = placed(made.mesh, &axis);
    made.mesh.validate().map_err(|defect| {
        AppError::Invalid(format!(
            "문양을 새긴 형상이 닫혀 있지 않습니다 ({defect:?})"
        ))
    })?;
    Ok(made)
}

/// 합치거나 조각하기 전의 처음 몸통과 그 자리.
pub(crate) fn origin(generator: &Generator) -> (&Generator, Transform) {
    match generator {
        Generator::Boolean { parts, .. } => {
            let (inner, transform) = origin(&parts[0].generator);
            (inner, parts[0].transform.compose(&transform))
        }
        Generator::Sculpted { source, .. } => origin(source),
        other => (other, Transform::IDENTITY),
    }
}

fn canvas(plain: &Generator) -> Result<Canvas, AppError> {
    let slab = |lean: f64, hollow| Ok(Canvas::Slab { lean, hollow });
    match *plain {
        // 벽을 편 것처럼 둘레를 따라 새긴다. 기울기는 바닥에서 입구까지로 어림한다.
        Generator::Coil {
            plan: Some(_),
            ref path,
            coil_mm,
            base_mm,
            ..
        } => {
            let (first, last) = (path[0], path[path.len() - 1]);
            let lean = (last[0] - first[0]).atan2(last[1] - first[1]).to_degrees();
            slab(lean, Some([base_mm, coil_mm]))
        }
        Generator::Freeform {
            ref rings,
            wall_mm,
            rim_mm,
            floor_mm,
            ..
        } => {
            // 둘레의 평균 반지름과 높이로 어림한다.
            let middle = |ring: &[[f64; 3]]| {
                let mean = |of: &dyn Fn(&[f64; 3]) -> f64| {
                    ring.iter().map(of).sum::<f64>() / ring.len() as f64
                };
                let [x, z] = [mean(&|p| p[0]), mean(&|p| p[2])];
                [mean(&|p| (p[0] - x).hypot(p[2] - z)), mean(&|p| p[1])]
            };
            let (first, last) = (middle(&rings[0]), middle(&rings[rings.len() - 1]));
            let lean = (last[0] - first[0]).atan2(last[1] - first[1]).to_degrees();
            let wall = wall_mm.max(rim_mm.unwrap_or(wall_mm));
            slab(lean, Some([floor_mm, wall]))
        }
        Generator::Wheel { .. }
        | Generator::Bowl { .. }
        | Generator::Coil { .. }
        | Generator::Cylinder { .. } => Ok(Canvas::Round),
        Generator::Lid {
            opening: Opening::Round { .. },
            ..
        } => Ok(Canvas::Lid),
        Generator::Extrusion { .. } => slab(0.0, None),
        Generator::Box { wall_mm, .. } => slab(0.0, wall_mm.map(|w| [w, w])),
        Generator::Tray {
            lean_deg,
            floor_mm,
            wall_mm,
            ..
        } => slab(
            lean_deg,
            Some([floor_mm, wall_mm / lean_deg.to_radians().cos()]),
        ),
        Generator::Lid { .. } => Err(AppError::Invalid(
            "네모난 뚜껑에는 문양을 넣을 수 없습니다. 판을 만들어 문양을 넣어 주세요".into(),
        )),
        Generator::Sweep { .. } | Generator::Spout { .. } => Err(AppError::Invalid(
            "손잡이와 물대에는 문양을 넣을 수 없습니다. 기물 몸통에 넣어 주세요".into(),
        )),
        Generator::Feet { .. } => Err(AppError::Invalid(
            "굽과 다리에는 문양을 넣을 수 없습니다. 기물 몸통에 넣어 주세요".into(),
        )),
        Generator::Boolean { .. } | Generator::Sculpted { .. } => {
            unreachable!("처음 몸통까지 따라갔다")
        }
    }
}

fn to_spec<'a>(texture: &Texture, picture: &'a [u8]) -> geo::Texture<'a> {
    geo::Texture {
        pattern: match texture.pattern {
            Pattern::Stamp {
                ref motif,
                size_mm,
                columns,
                rows,
                stagger,
                turn_deg,
                raised,
            } => geo::Pattern::Stamp {
                motif: match motif {
                    Motif::Dot => geo::Motif::Dot,
                    Motif::Ring => geo::Motif::Ring,
                    Motif::Square => geo::Motif::Square,
                    Motif::Flower => geo::Motif::Flower,
                    Motif::Leaf => geo::Motif::Leaf,
                    Motif::Image { .. } => geo::Motif::Image(picture),
                },
                size: size_mm,
                columns,
                rows,
                stagger,
                turn: turn_deg,
                raised,
            },
            Pattern::Comb {
                angle_deg,
                spacing_mm,
                wave_mm,
                wavelength_mm,
                loose,
            } => geo::Pattern::Comb {
                angle: angle_deg,
                spacing: spacing_mm,
                wave: wave_mm,
                wavelength: wavelength_mm,
                loose,
            },
            Pattern::Cloth {
                angle_deg,
                spacing_mm,
                loose,
            } => geo::Pattern::Cloth {
                angle: angle_deg,
                spacing: spacing_mm,
                loose,
            },
        },
        depth: texture.depth_mm,
        inside: texture.side == TextureSide::Inside,
        over: texture.lay == TextureLay::Over,
        low: texture.low_mm,
        high: texture.high_mm,
    }
}
