//! 표면 문양을 새기고 손맛까지 준 형상.

use crate::join::placed;
use crate::lid::body;
use crate::model::{build_mesh, inspect, size_of, Inspection, RADIAL_SEGMENTS};
use crate::sculpt::{check_mesh, DroopCheck, ShapeCheck, StandCheck};
use crate::wheel::thrown_of;
use crate::AppError;
use ceramic_domain::{
    Clay, Generator, Motif, Opening, Pattern, SceneObject, Texture, TextureLay, TextureSide, Touch,
    Transform,
};
use ceramic_geometry::{self as geo, Area, Canvas, Ground, Textured, TriangleMesh};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

type Recent = VecDeque<(Generator, Vec<Texture>, Option<Touch>, Arc<Textured>)>;

/// 검사, 표시, 측정할 때마다 다시 새기지 않도록 최근 결과를 남긴다.
static RECENT: Mutex<Recent> = Mutex::new(VecDeque::new());
const MAX_RECENT: usize = 6;

/// 0만 남은 손맛은 없는 것과 같다.
fn moving(touch: Option<&Touch>) -> Option<&Touch> {
    touch.filter(|t| !t.is_still())
}

/// 문양을 새기고 손맛을 준 메시.
pub fn build_surface(
    generator: &Generator,
    textures: &[Texture],
    touch: Option<&Touch>,
) -> Result<TriangleMesh, AppError> {
    if textures.is_empty() && moving(touch).is_none() {
        return build_mesh(generator);
    }
    Ok(finished(generator, textures, touch)?.mesh.clone())
}

/// `build_surface`와, 유약을 입힐 때 쓰는 삼각형마다의 구분.
pub fn build_glazed(
    generator: &Generator,
    textures: &[Texture],
    touch: Option<&Touch>,
) -> Result<(TriangleMesh, Vec<Area>), AppError> {
    let mesh = build_mesh(generator)?;
    let (pot, placement) = body(generator);
    let areas = if std::ptr::eq(pot, generator) {
        geo::areas(&mesh, &mesh)
    } else {
        geo::areas(&mesh, &placed(build_mesh(pot)?, &placement))
    };
    if textures.is_empty() && moving(touch).is_none() {
        return Ok((mesh, areas));
    }
    // 새긴 골 안에서 다시 가리면 안팎이 흔들리므로 매끈한 형상에서 나눈 것을 물려받는다.
    let made = finished(generator, textures, touch)?;
    let areas = made.parents.iter().map(|&t| areas[t as usize]).collect();
    Ok((made.mesh.clone(), areas))
}

/// 크기와 부피는 문양까지, 용량과 준비할 점토는 문양이 없는 형상으로 잰다.
pub fn inspect_object(object: &SceneObject, clay: &Clay) -> Result<Inspection, AppError> {
    let SceneObject {
        generator,
        textures,
        touch,
        ..
    } = object;
    let touch = moving(touch.as_ref());
    let mut report = inspect(generator, clay)?;
    let k = clay.forming_scale();
    if touch.is_some() {
        // 휜 벽과 낮아진 입구만큼 담기는 양과 흙이 달라진다.
        let bent = finished(generator, &[], touch)?;
        if report.capacity_ml.is_some() {
            let water = geo::water(&bent.mesh);
            report.capacity_ml = Some(water.volume / 1000.0);
            if report.spills_at_mm.is_some() {
                let low = bent.mesh.bounds().map_or(0.0, |(lo, _)| lo[1]);
                report.spills_at_mm = Some(water.level - low);
            }
        }
        let more = (bent.mesh.volume() - build_mesh(generator)?.volume()) / 1000.0 * k.powi(3);
        report.clay_volume_cm3 += more;
        report.clay_mass_g += more * clay.density_g_per_cm3;
    }
    if touch.is_none() && textures.is_empty() {
        return Ok(report);
    }
    let made = finished(generator, textures, touch)?;
    let volume = made.mesh.volume() / 1000.0;
    Ok(Inspection {
        finished: size_of(&made.mesh, 1.0),
        forming: size_of(&made.mesh, k),
        finished_volume_cm3: volume,
        forming_volume_cm3: volume * k.powi(3),
        ..report
    })
}

pub fn check_object(object: &SceneObject, clay: &Clay) -> Result<ShapeCheck, AppError> {
    let touch = object.touch.as_ref();
    let mut report = check_mesh(&build_surface(&object.generator, &object.textures, touch)?)?;
    report.stand = standing(&object.generator, clay)?;
    Ok(report)
}

/// 붙인 것을 뺀 몸통이 젖은 흙일 때 버티는지. 물레 기물은 굽을 깎기 전의 두꺼운 밑동으로 본다.
fn standing(generator: &Generator, clay: &Clay) -> Result<Option<StandCheck>, AppError> {
    let (pot, _) = body(generator);
    let hollow = match origin(pot).0 {
        Generator::Lid { .. } => false,
        plain => canvas(plain).is_ok(),
    };
    if !hollow {
        return Ok(None);
    }
    let k = clay.forming_scale();
    let mut mesh = match pot {
        Generator::Wheel { .. } => thrown_of(pot)?.mesh(RADIAL_SEGMENTS)?,
        _ => build_mesh(pot)?,
    };
    mesh.positions.iter_mut().flatten().for_each(|v| *v *= k);
    Ok(
        geo::stand(&mesh, clay.density_g_per_cm3).map(|stand| StandCheck {
            thickest_mm: stand.thickest[0],
            thickest_height_mm: stand.thickest[1],
            thinnest_mm: stand.thinnest,
            droop: stand.droop.map(|d| DroopCheck {
                height_mm: d.height,
                reach_mm: d.reach,
                inward: d.inward,
                load: d.load,
            }),
        }),
    )
}

/// 손맛이 휘는 기준과, 그 기준이 놓인 몸통의 축. 휠 벽이 없으면 `None`.
fn touch_of(
    generator: &Generator,
    touch: Option<&Touch>,
) -> Result<Option<(geo::Touch, Transform)>, AppError> {
    let Some(touch) = moving(touch) else {
        return Ok(None);
    };
    let (plain, axis) = origin(generator);
    let size = match *plain {
        Generator::Coil { coil_mm, .. } => Some(coil_mm),
        Generator::Wheel { .. }
        | Generator::Bowl { .. }
        | Generator::Freeform { .. }
        | Generator::Tray { .. }
        | Generator::Box { .. }
        | Generator::Cylinder { .. } => None,
        _ => {
            return Err(AppError::Invalid(
                "손맛은 벽을 세운 기물의 몸통에만 줄 수 있습니다".into(),
            ))
        }
    };
    let (pot, at) = body(generator);
    let pot = placed(build_mesh(pot)?, &axis.inverse().compose(&at));
    let spec = geo::TouchSpec {
        sway: touch.sway_mm,
        rim: touch.rim_mm,
        coil: size.map(|size| (size, touch.coil)),
        seed: touch.seed,
    };
    Ok(geo::Touch::new(&pot, &spec)?.map(|made| (made, axis)))
}

/// 손맛을 준 기물에서, 반듯한 기물의 점과 실제로 보이는 점을 서로 옮긴다.
pub(crate) struct Bent(Option<(geo::Touch, Transform)>);

impl Bent {
    pub(crate) fn new(generator: &Generator, touch: Option<&Touch>) -> Result<Self, AppError> {
        Ok(Self(touch_of(generator, touch)?))
    }

    /// 반듯한 기물의 점이 보이는 자리.
    pub(crate) fn seen(&self, p: [f64; 3]) -> [f64; 3] {
        self.carry(p, geo::Touch::apply)
    }

    /// 보이는 점이 반듯한 기물에서 있던 자리.
    pub(crate) fn plain(&self, p: [f64; 3]) -> [f64; 3] {
        self.carry(p, geo::Touch::undo)
    }

    fn carry(&self, p: [f64; 3], by: impl Fn(&geo::Touch, [f64; 3]) -> [f64; 3]) -> [f64; 3] {
        match &self.0 {
            Some((touch, axis)) => axis.apply(by(touch, axis.inverse().apply(p))),
            None => p,
        }
    }
}

/// 이 기물에서 휠 수 있는 가장 큰 값.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TouchLimits {
    pub sway_mm: f64,
    pub rim_mm: f64,
}

pub fn touch_limits(generator: &Generator) -> Result<TouchLimits, AppError> {
    const MOST_MM: f64 = 50.0;
    let most = Touch {
        sway_mm: MOST_MM,
        rim_mm: MOST_MM,
        coil: 0.0,
        seed: 0,
    };
    let [sway_mm, rim_mm] =
        touch_of(generator, Some(&most))?.map_or([0.0; 2], |(touch, _)| touch.applied());
    Ok(TouchLimits { sway_mm, rim_mm })
}

/// 자유형 기물의 뼈대처럼, 휜 표면 위에 그릴 점들을 옮긴다.
pub fn touched_points(
    generator: &Generator,
    touch: &Touch,
    points: &[[f64; 3]],
) -> Result<Vec<[f64; 3]>, AppError> {
    let bent = Bent::new(generator, Some(touch))?;
    Ok(points.iter().map(|&p| bent.seen(p)).collect())
}

/// 붙인 것을 뺀 몸통에 손맛을 준 형상. `generator`의 자리에 놓여 있다.
pub(crate) fn bent_body(
    generator: &Generator,
    touch: Option<&Touch>,
) -> Result<TriangleMesh, AppError> {
    let (pot, at) = body(generator);
    let mesh = placed(build_mesh(pot)?, &at);
    Ok(match touch_of(generator, touch)? {
        Some((touch, axis)) => bend(&touch, &axis, &mesh)?.0,
        None => mesh,
    })
}

fn bend(
    touch: &geo::Touch,
    axis: &Transform,
    mesh: &TriangleMesh,
) -> Result<(TriangleMesh, Vec<u32>), AppError> {
    let (bent, parents) = touch.bend(&placed(mesh.clone(), &axis.inverse()))?;
    Ok((placed(bent, axis), parents))
}

fn finished(
    generator: &Generator,
    textures: &[Texture],
    touch: Option<&Touch>,
) -> Result<Arc<Textured>, AppError> {
    let touch = moving(touch);
    let recent = || RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((.., made)) = recent()
        .iter()
        .find(|(g, x, t, _)| x == textures && t.as_ref() == touch && g == generator)
    {
        return Ok(made.clone());
    }
    let made = match touch {
        // 손맛만 바꿀 때 문양을 다시 새기지 않는다.
        Some(_) if !textures.is_empty() => finished(generator, textures, None)?,
        None => Arc::new(compute(generator, textures)?),
        Some(_) => {
            let mesh = build_mesh(generator)?;
            Arc::new(Textured {
                parents: (0..mesh.indices.len() as u32).collect(),
                mesh,
            })
        }
    };
    let made = match touch_of(generator, touch)? {
        Some((touch, axis)) => {
            let (mesh, from) = bend(&touch, &axis, &made.mesh)?;
            mesh.validate().map_err(|defect| {
                AppError::Invalid(format!("손맛을 준 형상이 닫혀 있지 않습니다 ({defect:?})"))
            })?;
            Arc::new(Textured {
                mesh,
                parents: from.iter().map(|&t| made.parents[t as usize]).collect(),
            })
        }
        None => made,
    };
    let mut recent = recent();
    recent.push_front((
        generator.clone(),
        textures.to_vec(),
        touch.copied(),
        made.clone(),
    ));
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
            Pattern::Fingers {
                size_mm,
                loose,
                seed,
            } => geo::Pattern::Fingers {
                size: size_mm,
                loose,
                seed,
            },
        },
        depth: texture.depth_mm,
        inside: texture.side == TextureSide::Inside,
        over: texture.lay == TextureLay::Over,
        low: texture.low_mm,
        high: texture.high_mm,
    }
}
