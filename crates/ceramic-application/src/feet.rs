//! 기물의 바닥을 재서 굽과 다리 붙이기.

use crate::join::placed;
use crate::model::{freeform_of, plan_of, tray_of};
use crate::surface::origin;
use crate::AppError;
use ceramic_domain::{BooleanOperation, FeetForm, Generator, LegShape, Part, Plan, Transform};
use ceramic_geometry::{self as geo, Probe, TriangleMesh};

pub(crate) const NOT_ATTACHED: &str = "굽과 다리는 기물에 붙여야 모양이 정해집니다";

pub(crate) const ALREADY: &str = "이미 굽이나 다리가 붙어 있는 기물입니다";

/// 벽 속으로 묻어 이음 면이 겹치지 않게 하는 깊이
const EMBED_MM: f64 = 1.2;
/// 밑면이 이보다 가파르면 붙을 자리가 아니라고 본다.
const STEEPEST_DEG: f64 = 65.0;

pub(crate) fn feet_of(generator: &Generator) -> Option<geo::Feet> {
    let &Generator::Feet {
        form,
        height_mm,
        inset_mm,
        lean_deg,
        flare_mm,
        turn_deg,
        ..
    } = generator
    else {
        return None;
    };
    Some(geo::Feet {
        form: match form {
            FeetForm::Ring { width_mm, notches } => geo::FeetForm::Ring {
                width: width_mm,
                notches: notches.map(|n| geo::Notches {
                    count: n.count,
                    width: n.width_mm,
                    height: n.height_mm,
                }),
            },
            FeetForm::Legs {
                shape,
                count,
                width_mm,
                tip_mm,
                thickness_mm,
            } => geo::FeetForm::Legs {
                shape: match shape {
                    LegShape::Round => geo::LegShape::Round,
                    LegShape::Slab => geo::LegShape::Slab,
                    LegShape::Ball => geo::LegShape::Ball,
                },
                count,
                width: width_mm,
                tip: tip_mm,
                thickness: thickness_mm,
            },
        },
        height: height_mm,
        inset: inset_mm,
        lean_deg,
        flare: flare_mm,
        turn_deg,
    })
}

/// `body` 밑에 붙인 굽. `base`는 이미 자리에 놓인 `body`의 형상이다.
pub(crate) fn attached(
    feet: &Generator,
    body: &Part,
    base: &TriangleMesh,
) -> Result<TriangleMesh, AppError> {
    if feet_drop(&body.generator) > 0.0 {
        return Err(AppError::Invalid(ALREADY.into()));
    }
    let feet = feet_of(feet).expect("굽만 붙인다");
    let (plain, axis) = origin(&body.generator);
    let axis = body.transform.compose(&axis);
    let plan = bottom(plain)?;
    let upright = placed(base.clone(), &axis.inverse());
    let probe = Probe::new(&upright);
    let below = upright.bounds().map_or(0.0, |(lo, _)| lo[1]) - 1.0;
    let gentle = STEEPEST_DEG.to_radians().cos();
    let up = [0.0, 1.0, 0.0];
    let under = |x: f64, z: f64| {
        let from = [x, below, z];
        let (distance, n) = probe.first(from, up)?;
        let steepness = -n[1] / n.iter().map(|v| v * v).sum::<f64>().sqrt();
        let thick = probe.exit(from, up, f64::INFINITY)? - distance;
        (steepness >= gentle).then_some((below + distance, EMBED_MM.min(thick / 2.0)))
    };
    Ok(placed(feet.mesh(&plan, Some(&under))?, &axis))
}

/// 처음 형상의 바닥 둘레. 굽을 어디에 둘지 정하는 기준이다.
pub(crate) fn bottom(plain: &Generator) -> Result<geo::Plan, AppError> {
    let round = |diameter: f64| geo::Plan::Ellipse {
        width: diameter,
        depth: diameter,
    };
    Ok(match plain {
        Generator::Tray {
            height_mm,
            lean_deg,
            ..
        } => tray_of(plain)
            .expect("판 기물이다")
            .plan
            .grown(-height_mm * lean_deg.to_radians().tan())?,
        Generator::Extrusion { outline, .. } => geo::Plan::Drawn {
            outline: outline.clone(),
            corner: 0.0,
        },
        &Generator::Box {
            width_mm, depth_mm, ..
        } => geo::Plan::Rectangle {
            width: width_mm,
            depth: depth_mm,
            corner: 0.0,
        },
        Generator::Cylinder { diameter_mm, .. } => round(*diameter_mm),
        // 바닥이 둥글면 옆으로 너무 올라가지 않는 자리에 붙인다.
        Generator::Bowl {
            diameter_mm,
            foot_mm,
            ..
        } => round(foot_mm.max(0.35 * diameter_mm)),
        Generator::Coil {
            plan: Some(plan),
            coil_mm,
            ..
        } => plan_of(plan).grown(coil_mm / 2.0)?,
        Generator::Freeform { .. } => {
            const POINTS: usize = 48;
            let base = freeform_of(plain).expect("자유형이다")?.base();
            geo::Plan::Drawn {
                outline: base
                    .iter()
                    .step_by(base.len().div_ceil(POINTS))
                    .copied()
                    .collect(),
                corner: 0.0,
            }
        }
        Generator::Coil { path, coil_mm, .. } => round(2.0 * path[0][0] + coil_mm),
        Generator::Wheel { foot: Some(_), .. } => {
            return Err(AppError::Invalid(
                "이미 굽을 깎은 기물입니다. 깎은 굽을 지우면 굽이나 다리를 붙일 수 있습니다".into(),
            ))
        }
        Generator::Wheel { outer, .. } => {
            let widest = outer.iter().map(|p| p[0]).fold(0.0, f64::max);
            round((2.0 * outer[0][0]).max(0.5 * widest))
        }
        Generator::Sweep { .. }
        | Generator::Spout { .. }
        | Generator::Lid { .. }
        | Generator::Feet { .. } => {
            return Err(AppError::Invalid(
                "굽과 다리는 바닥이 있는 기물에만 붙일 수 있습니다".into(),
            ))
        }
        Generator::Boolean { .. } | Generator::Sculpted { .. } => {
            unreachable!("처음 형상까지 따라갔다")
        }
    })
}

/// 굽이나 다리가 기물의 바닥에서 땅까지 내려온 높이. 붙어 있지 않으면 0이다.
pub(crate) fn feet_drop(generator: &Generator) -> f64 {
    match generator {
        Generator::Boolean {
            operation, parts, ..
        } => parts[1..]
            .iter()
            .filter(|_| *operation == BooleanOperation::Union)
            .find_map(|p| match p.generator {
                Generator::Feet { height_mm, .. } => Some(height_mm),
                _ => None,
            })
            .unwrap_or_else(|| feet_drop(&parts[0].generator)),
        Generator::Sculpted { source, .. } => feet_drop(source),
        _ => 0.0,
    }
}

/// 떼어 낸 굽이 붙어 있을 때의 모양을 지키도록 바닥 둘레를 적고, 놓일 자리를 돌려준다.
pub(crate) fn detach(feet: &mut Generator, body: &Part) -> Result<Transform, AppError> {
    let (plain, axis) = origin(&body.generator);
    if let Generator::Feet { plan, .. } = feet {
        *plan = Some(plan_from(bottom(plain)?));
    }
    Ok(body.transform.compose(&axis))
}

fn plan_from(plan: geo::Plan) -> Plan {
    match plan {
        geo::Plan::Polygon {
            sides,
            diameter,
            corner,
        } => Plan::Polygon {
            sides,
            diameter_mm: diameter,
            corner_mm: corner,
        },
        geo::Plan::Rectangle {
            width,
            depth,
            corner,
        } => Plan::Rectangle {
            width_mm: width,
            depth_mm: depth,
            corner_mm: corner,
        },
        geo::Plan::Ellipse { width, depth } => Plan::Ellipse {
            width_mm: width,
            depth_mm: depth,
        },
        geo::Plan::Drawn { outline, corner } => Plan::Drawn {
            outline,
            corner_mm: corner,
        },
    }
}

/// 땅에 닿는 점들 밖으로 무게중심이 나가 넘어지기 시작하는 기울기(도).
pub(crate) fn tipping(mesh: &TriangleMesh) -> f64 {
    const TOUCH_MM: f64 = 0.1;
    let (mut volume, mut moment) = (0.0, [0.0; 3]);
    for t in &mesh.indices {
        let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
        let six = a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        volume += six;
        for k in 0..3 {
            moment[k] += six * (a[k] + b[k] + c[k]) / 4.0;
        }
    }
    let center = moment.map(|m| m / volume);
    let ground = mesh.bounds().map_or(0.0, |(lo, _)| lo[1]);
    let touching: Vec<[f64; 2]> = mesh
        .positions
        .iter()
        .filter(|p| p[1] < ground + TOUCH_MM)
        .map(|p| [p[0] - center[0], p[2] - center[2]])
        .collect();
    // 볼록껍질의 변까지 거리는, 모든 방향에서 가장 멀리 닿는 점까지의 거리 가운데 가장 짧은 것과 같다.
    let reach = (0..720)
        .map(|i| {
            let (s, c) = (f64::from(i) / 2.0).to_radians().sin_cos();
            touching
                .iter()
                .map(|p| p[0] * c + p[1] * s)
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .fold(f64::INFINITY, f64::min);
    reach.max(0.0).atan2(center[1] - ground).to_degrees()
}
