//! 파트 합치기와 빼기.

use crate::feet::{attached, ALREADY};
use crate::model::{build_mesh, coil_of, freeform_of, handle_of, tray_of, RADIAL_SEGMENTS};
use crate::wheel::section_of;
use crate::AppError;
use ceramic_domain::{BooleanOperation, Generator, Part, Transform};
use ceramic_geometry::{self as geo, BooleanOp, GeometryError, Probe, Spout, TriangleMesh};
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

/// 같은 형상을 검사, 표시, 측정할 때마다 다시 계산하지 않도록 최근 결과를 남긴다.
static RECENT: Mutex<VecDeque<(Key, TriangleMesh)>> = Mutex::new(VecDeque::new());
const MAX_RECENT: usize = 8;

type Key = (BooleanOperation, bool, Vec<Part>);

pub(crate) fn join_mesh(
    operation: BooleanOperation,
    trim_inside: bool,
    parts: &[Part],
) -> Result<TriangleMesh, AppError> {
    let recent = || RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, mesh)) = recent()
        .iter()
        .find(|((o, t, p), _)| *o == operation && *t == trim_inside && p == parts)
    {
        return Ok(mesh.clone());
    }
    let mesh = compute(operation, trim_inside, parts)?;
    let mut recent = recent();
    recent.push_front(((operation, trim_inside, parts.to_vec()), mesh.clone()));
    recent.truncate(MAX_RECENT);
    Ok(mesh)
}

fn compute(
    operation: BooleanOperation,
    trim_inside: bool,
    parts: &[Part],
) -> Result<TriangleMesh, AppError> {
    let invalid = |message: &str| Err(AppError::Invalid(message.into()));
    let named = |part: &Part, e: AppError| AppError::Invalid(format!("'{}': {e}", part.name));
    // 조각한 표면은 스스로 겹친 곳이 있을 수 있어 느리지만 튼튼한 방식으로 계산한다.
    let sculpted = |parts: &[Part]| parts.iter().any(|p| !p.generator.sculpts().is_empty());
    let (robust, rough_others) = (sculpted(parts), sculpted(&parts[1..]));
    let boolean = |a: &TriangleMesh, b: &TriangleMesh, op| geo::boolean(a, b, op, robust);
    let build = |part: &Part| {
        build_mesh(&part.generator)
            .map(|mesh| placed(mesh, &part.transform))
            .map_err(|e| named(part, e))
    };
    let is_feet = |p: &&Part| matches!(p.generator, Generator::Feet { .. });
    if parts[1..].iter().filter(is_feet).count() > 1 {
        return invalid(ALREADY);
    }
    let mut base = build(&parts[0])?;
    let mut spouts = Vec::new();
    let mut others: Option<TriangleMesh> = None;
    for part in &parts[1..] {
        let spout = match operation {
            BooleanOperation::Union => spout(part).map_err(|e| named(part, e.into()))?,
            BooleanOperation::Difference => None,
        };
        // 물대는 속을 채운 채로 붙인 뒤, 몸통 벽까지 한꺼번에 물길을 낸다.
        let mesh = match &spout {
            Some((spout, strainer)) => {
                let crossing = crossing(&base, part, spout);
                let solid = placed(spout.solid(crossing.back), &part.transform);
                spouts.push((part, spout.clone(), *strainer, crossing));
                solid
            }
            None if matches!(part.generator, Generator::Feet { .. })
                && operation == BooleanOperation::Union =>
            {
                attached(&part.generator, &parts[0], &base).map_err(|e| named(part, e))?
            }
            None => match handle_of(&part.generator) {
                // 손잡이는 붙을 벽을 재서 그 모양대로 퍼지게 한다.
                Some(handle) if operation == BooleanOperation::Union => {
                    let mesh = handle
                        .and_then(|h| h.attached(&Probe::new(&base), |p| part.transform.apply(p)))
                        .map_err(|e| named(part, e.into()))?;
                    placed(mesh, &part.transform)
                }
                _ => build(part)?,
            },
        };
        others = Some(match others {
            Some(all) => geo::boolean(&all, &mesh, BooleanOp::Union, rough_others)?,
            None => mesh,
        });
    }
    let mut others = others.expect("파트 수는 검사를 마쳤다");

    let mesh = match operation {
        BooleanOperation::Union => {
            if trim_inside {
                if let Some(space) = cavity(&parts[0].generator)? {
                    let space = placed(space, &parts[0].transform);
                    others = boolean(&others, &space, BooleanOp::Difference)?;
                } else {
                    others = outside(&others, &base, boolean)?;
                }
                if others.indices.is_empty() {
                    return invalid(
                        "붙일 파트가 모두 기물 안쪽에 있어 잘려 나갑니다. 바깥으로 옮겨 주세요",
                    );
                }
            }
            for (part, spout, strainer, crossing) in &spouts {
                let Crossing { back, front } = *crossing;
                let channel = placed(spout.channel(back + 1.0), &part.transform);
                others = boolean(&others, &channel, BooleanOp::Difference)?;
                // 거름망이 있으면 몸통 벽은 남기고 작은 구멍만 낸다.
                let cut = match strainer {
                    Some(hole) => {
                        let holes = spout
                            .strainer(*hole, back + 1.0, front)
                            .map_err(|e| named(part, e.into()))?;
                        placed(holes, &part.transform)
                    }
                    None => channel,
                };
                base = boolean(&base, &cut, BooleanOp::Difference)?;
            }
            boolean(&base, &others, BooleanOp::Union)?
        }
        BooleanOperation::Difference => {
            let rest = boolean(&base, &others, BooleanOp::Difference)?;
            if rest.indices.is_empty() {
                return invalid("빼고 나면 남는 부분이 없습니다");
            }
            if base.volume() - rest.volume() <= 1e-9 * base.volume() {
                return invalid("파트가 서로 겹치지 않아 깎이는 부분이 없습니다");
            }
            rest
        }
    };
    // 곡면끼리 만나는 자리에서는 계산 오차로 부스러기가 떨어질 수 있다.
    let mesh = geo::tidy(&mesh)?.without_specks();
    mesh.validate().map_err(|defect| {
        AppError::Invalid(format!("닫힌 형상을 만들 수 없습니다 ({defect:?})"))
    })?;
    let bodies = mesh.shell_volumes().iter().filter(|&&v| v > 0.0).count();
    match operation {
        _ if bodies == 1 => Ok(mesh),
        BooleanOperation::Union => Err(AppError::Invalid(format!(
            "서로 떨어진 부분이 있습니다 ({bodies}덩어리). 파트가 1mm 이상 겹치게 옮겨 주세요"
        ))),
        BooleanOperation::Difference => Err(AppError::Invalid(format!(
            "깎고 나면 {bodies}조각으로 나뉩니다. 이어진 부분이 남게 옮겨 주세요"
        ))),
    }
}

/// 조각한 기물의 벽에 잘린 조각 가운데 벽에 둘러싸이지 않은 것만 남긴다.
///
/// 자른 면이 벽의 표면과 겹치면 계산이 불안정하므로, 살짝 얇은 기물로 잘라 이음 면을 벽 속에 묻는다.
fn outside(
    others: &TriangleMesh,
    base: &TriangleMesh,
    boolean: impl Fn(&TriangleMesh, &TriangleMesh, BooleanOp) -> Result<TriangleMesh, GeometryError>,
) -> Result<TriangleMesh, AppError> {
    const EMBED_MM: f64 = 0.2;
    let pieces = boolean(others, &base.offset(-EMBED_MM), BooleanOp::Difference)?.shells();
    let inside = geo::enclosed(base, &pieces);
    let mut kept = TriangleMesh::default();
    for (piece, _) in pieces.iter().zip(inside).filter(|(_, inside)| !inside) {
        kept.append(piece);
    }
    Ok(kept)
}

fn spout(part: &Part) -> Result<Option<(Spout, Option<f64>)>, GeometryError> {
    let Generator::Spout {
        path,
        base_mm,
        tip_mm,
        wall_mm,
        strainer_mm,
    } = &part.generator
    else {
        return Ok(None);
    };
    Ok(Some((
        geo::spout(path, *base_mm, *tip_mm, *wall_mm)?,
        *strainer_mm,
    )))
}

/// 물대가 몸통 벽을 지나는 구간. 뿌리에서 안쪽과 바깥쪽으로 잰 거리다.
struct Crossing {
    back: f64,
    front: f64,
}

/// 휜 벽을 비스듬히 만나므로 뿌리 둘레를 모두 재서 벽을 완전히 지나는 거리를 구한다.
fn crossing(base: &TriangleMesh, part: &Part, spout: &Spout) -> Crossing {
    const MARGIN_MM: f64 = 0.5;
    let probe = Probe::new(base);
    let (points, inward) = spout.root();
    let origin = part.transform.apply([0.0; 3]);
    let tip = part.transform.apply(inward);
    let inward = [0, 1, 2].map(|k| tip[k] - origin[k]);
    // 뿌리가 이미 기물 안으로 들어와 있어도 되도록 바깥으로 물러난 곳에서 잰다.
    let outside = spout.root_diameter();
    let (mut back, mut front) = (0.0_f64, 0.0_f64);
    for p in points {
        let p = part.transform.apply(p);
        let from = [0, 1, 2].map(|k| p[k] - inward[k] * outside);
        // 벽을 비껴 건너편에 닿는 광선은 뺀다.
        if let Some(exit) = probe.exit(from, inward, 3.0 * outside) {
            back = back.max(exit - outside);
            if let Some((enter, _)) = probe.first(from, inward) {
                front = front.max(outside - enter);
            }
        }
    }
    Crossing {
        back: back + MARGIN_MM,
        front: front + MARGIN_MM,
    }
}

pub(crate) fn placed(mut mesh: TriangleMesh, transform: &Transform) -> TriangleMesh {
    if *transform != Transform::IDENTITY {
        for p in &mut mesh.positions {
            *p = transform.apply(*p);
        }
    }
    mesh
}

/// 치수로 만든 기물의 안쪽 공간. 벽과 닿는 면은 기물과 같은 정점을 써서 자른 자리가 안쪽 면에 정확히 맞는다.
fn cavity(generator: &Generator) -> Result<Option<TriangleMesh>, AppError> {
    let raised = |mesh: TriangleMesh, y: f64| {
        let up = Transform {
            position: [0.0, y, 0.0],
            ..Transform::IDENTITY
        };
        placed(mesh, &up)
    };
    Ok(match *generator {
        Generator::Cylinder {
            diameter_mm,
            height_mm,
            wall_mm: Some(wall),
        } => {
            let inner = diameter_mm / 2.0 - wall;
            let space = geo::cylinder(inner, height_mm - wall, RADIAL_SEGMENTS, 1)?;
            Some(raised(space, wall))
        }
        Generator::Box {
            width_mm,
            depth_mm,
            height_mm,
            wall_mm: Some(wall),
        } => {
            let [w, d] = [width_mm, depth_mm].map(|v| v - 2.0 * wall);
            Some(raised(geo::block(w, d, height_mm - wall)?, wall))
        }
        Generator::Coil { .. } => Some(
            coil_of(generator)
                .expect("코일이다")?
                .cavity(RADIAL_SEGMENTS)?,
        ),
        Generator::Freeform { .. } => Some(freeform_of(generator).expect("자유형이다")?.cavity()?),
        Generator::Bowl {
            diameter_mm,
            height_mm,
            foot_mm,
            wall_mm,
        } => {
            let bowl = geo::bowl(diameter_mm, height_mm, foot_mm, wall_mm)?;
            Some(bowl.cavity(RADIAL_SEGMENTS)?)
        }
        Generator::Wheel { .. } => Some(section_of(generator)?.cavity(RADIAL_SEGMENTS)?),
        Generator::Tray { .. } => Some(tray_of(generator).expect("판 기물이다").cavity()?),
        Generator::Boolean { ref parts, .. } => {
            cavity(&parts[0].generator)?.map(|space| placed(space, &parts[0].transform))
        }
        _ => None,
    })
}
