//! 다른 방법으로 만든 기물을 자유형의 점으로 옮긴다.

use crate::model::{build_mesh, plan_of};
use crate::AppError;
use ceramic_domain::{Generator, PointEdge, Smoothing};
use ceramic_geometry::{self as geo, Probe, TriangleMesh};

/// 입구와 아래쪽 두께가 이보다 다르면 따로 적는다.
const UNEVEN_MM: f64 = 0.3;

fn round(value: f64, step: f64) -> f64 {
    (value / step).round() / (1.0 / step)
}

/// 겉모양과 두께를 이어받은 자유형 기물.
///
/// 깎은 굽은 깎기 전의 모양으로, 코일 자국은 다듬은 면으로 옮긴다.
pub fn into_freeform(generator: &Generator) -> Result<Generator, AppError> {
    generator.validate()?;
    let refuse = |text: &str| Err(AppError::Invalid(text.into()));
    let mut source = generator.clone();
    // (둘레, 벽, 바닥, 구석). 없는 값은 만들어진 기물에서 잰다.
    let (plan, wall, floor, corner) = match &mut source {
        Generator::Wheel {
            inner,
            wall_mm,
            corner_mm,
            foot,
            ..
        } => {
            *foot = None;
            (None, inner.is_none().then_some(*wall_mm), None, *corner_mm)
        }
        Generator::Coil {
            plan,
            base_mm,
            coil_mm,
            smoothed,
            ..
        } => {
            *smoothed = Smoothing::Both;
            (plan.clone(), None, Some(*base_mm), *coil_mm / 2.0)
        }
        Generator::Bowl {
            diameter_mm,
            wall_mm,
            ..
        } => (None, Some(*wall_mm), Some(*wall_mm), *diameter_mm * 0.1),
        Generator::Cylinder {
            wall_mm: Some(wall),
            ..
        } => (None, Some(*wall), Some(*wall), 0.0),
        Generator::Box {
            width_mm,
            depth_mm,
            wall_mm: Some(wall),
            ..
        } => {
            let plan = ceramic_domain::Plan::Rectangle {
                width_mm: *width_mm,
                depth_mm: *depth_mm,
                corner_mm: 0.0,
            };
            (Some(plan), Some(*wall), Some(*wall), 0.0)
        }
        Generator::Tray {
            dividers: Some(_), ..
        } => {
            return refuse("칸막이가 있는 기물은 점으로 옮길 수 없습니다. 칸막이를 먼저 빼 주세요")
        }
        Generator::Tray {
            plan,
            wall_mm,
            floor_mm,
            fillet_mm,
            ..
        } => (
            Some(plan.clone()),
            Some(*wall_mm),
            Some(*floor_mm),
            *fillet_mm,
        ),
        Generator::Freeform { .. } => return refuse("이미 점으로 만든 기물입니다"),
        _ => return refuse("속이 빈 기물만 점으로 옮길 수 있습니다"),
    };
    let mesh = build_mesh(&source)?;
    let probe = Probe::new(&mesh);
    let (lo, hi) = mesh.bounds().expect("비어 있지 않은 기물이다");
    let height = hi[1] - lo[1];
    let thick = |share: f64| wall.map_or_else(|| wall_at(&probe, lo, hi, share), Ok);
    let (lower, upper) = (round(thick(0.45)?, 0.1), round(thick(0.88)?, 0.1));
    let floor = match (floor, generator) {
        // 굽이 있으면 가운데 바닥 두께가 굽 안쪽 천장에서 잰 값이라, 채워진 바닥을 다시 잰다.
        (None, Generator::Wheel { floor_mm, foot, .. }) if foot.is_none() => *floor_mm,
        (None, _) => {
            let original = build_mesh(generator)?;
            let (down, _) = Probe::new(&original)
                .first([0.013, hi[1] + 1.0, 0.017], [0.0, -1.0, 0.0])
                .filter(|(down, _)| *down < height)
                .ok_or_else(|| AppError::Invalid("안쪽 바닥을 찾지 못했습니다".into()))?;
            hi[1] + 1.0 - down - lo[1]
        }
        (Some(floor), _) => floor,
    };
    let traced = geo::retrace(&mesh, plan.as_ref().map(plan_of).as_ref(), upper)?;
    let edges = traced
        .edges
        .iter()
        .map(|e| PointEdge {
            ring: e.ring,
            point: e.point,
            level: e.level,
            upright: e.upright,
        })
        .collect();
    let made = Generator::Freeform {
        rings: traced.rings,
        wall_mm: lower,
        rim_mm: ((upper - lower).abs() >= UNEVEN_MM).then_some(upper),
        floor_mm: round(floor, 0.1),
        corner_mm: round(corner, 0.5),
        edges,
    };
    fitted(made, &mesh)
}

/// 바깥에서 가운데로 쏜 광선으로 잰, 벽에 직각인 두께.
fn wall_at(probe: &Probe, lo: [f64; 3], hi: [f64; 3], share: f64) -> Result<f64, AppError> {
    let from = [hi[0] + 10.0, lo[1] + (hi[1] - lo[1]) * share, 0.017];
    let inward = [-1.0, 0.0, 0.0];
    probe
        .first(from, inward)
        .and_then(|(distance, normal)| {
            let at = [from[0] - distance, from[1], from[2]];
            let facing = probe.facing(at, normal, 3.0);
            probe.exit(at, facing.map(|v| -v), hi[0] - lo[0])
        })
        .ok_or_else(|| AppError::Invalid("벽 두께를 재지 못했습니다".into()))
}

/// 바깥 크기가 원래 기물과 같아지도록 점을 늘인다.
fn fitted(mut made: Generator, original: &TriangleMesh) -> Result<Generator, AppError> {
    let (lo, hi) = original.bounds().expect("비어 있지 않은 기물이다");
    for _ in 0..3 {
        let mesh = build_mesh(&made)?;
        let (low, high) = mesh.bounds().expect("비어 있지 않은 기물이다");
        let Generator::Freeform { rings, .. } = &mut made else {
            unreachable!("자유형이다")
        };
        for p in rings.iter_mut().flatten() {
            for k in 0..3 {
                let scale = (hi[k] - lo[k]) / (high[k] - low[k]);
                let (from, to) = if k == 1 {
                    (0.0, 0.0)
                } else {
                    ((low[k] + high[k]) / 2.0, (lo[k] + hi[k]) / 2.0)
                };
                p[k] = to + (p[k] - from) * scale;
            }
        }
    }
    let Generator::Freeform { rings, .. } = &mut made else {
        unreachable!("자유형이다")
    };
    for p in rings.iter_mut().flatten() {
        *p = p.map(|v| (v * 1000.0).round() / 1000.0 + 0.0);
    }
    build_mesh(&made)?;
    Ok(made)
}
