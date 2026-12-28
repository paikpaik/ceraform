//! 표면을 눌러 벽 한 겹에 구멍 뚫기.

use crate::{build_mesh, AppError};
use ceramic_domain::{BooleanOperation, Generator, Part, Transform};
use ceramic_geometry::Probe;
use std::f64::consts::TAU;

/// 표면에서 고른 자리. 객체 자신의 축 기준이다.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spot {
    pub point: [f64; 3],
    pub normal: [f64; 3],
}

const MAX_REPEAT: u32 = 36;
const MARGIN_MM: f64 = 0.5;

/// `spot`에서 벽 한 겹만 뚫는다. 구멍은 파트로 남아 나중에 크기를 바꾸거나 없앨 수 있다.
pub(crate) fn pierce(
    name: &str,
    generator: Generator,
    spot: Spot,
    diameter_mm: f64,
    repeat: u32,
) -> Result<Generator, AppError> {
    let invalid = |message: &str| AppError::Invalid(message.into());
    let length = spot.normal.iter().map(|v| v * v).sum::<f64>().sqrt();
    let sound = spot.point.iter().chain(&spot.normal).all(|v| v.is_finite()) && length > 0.0;
    if !sound || !(diameter_mm > 0.0 && diameter_mm <= 1000.0) {
        return Err(invalid("구멍 지름은 0보다 크고 1,000mm 이하여야 합니다"));
    }
    if !(1..=MAX_REPEAT).contains(&repeat) {
        return Err(invalid("구멍은 둘레로 36개까지 되풀이할 수 있습니다"));
    }
    let mesh = build_mesh(&generator)?;
    let probe = Probe::new(&mesh);
    let radius = diameter_mm / 2.0;
    let out = probe.facing(spot.point, spot.normal, radius.max(4.0));
    let into = out.map(|v| -v);
    let turn = upright_to(out);

    // 휜 벽에서는 구멍 둘레의 표면이 가운데보다 높거나 낮으므로 둘레까지 재서 넉넉히 뚫는다.
    let lift = 2.0 * radius + 1.0;
    let start = |x: f64, z: f64| {
        Transform {
            position: spot.point,
            ..turn.clone()
        }
        .apply([x, lift, z])
    };
    let center = probe
        .exit(start(0.0, 0.0), into, f64::INFINITY)
        .ok_or_else(|| invalid("뚫을 벽을 찾지 못했습니다. 기물 표면을 눌러 주세요"))?;
    let (mut top, mut bottom) = (0.0_f64, lift - center);
    for i in 0..16 {
        let (s, c) = (TAU * f64::from(i) / 16.0).sin_cos();
        let from = start(radius * c, radius * s);
        if let Some((distance, _)) = probe.first(from, into) {
            top = top.max(lift - distance);
        }
        // 벽을 비껴 건너편까지 가는 광선은 뺀다.
        if let Some(exit) = probe.exit(from, into, center + 2.0 * diameter_mm) {
            bottom = bottom.min(lift - exit);
        }
    }
    // 가까운 손잡이까지 깎지 않도록 표면에서 구멍 반지름보다 멀리는 나가지 않는다.
    let (top, bottom) = (top.min(radius) + MARGIN_MM, bottom - MARGIN_MM);
    let hole = Part {
        name: "구멍".into(),
        transform: Transform {
            position: [0, 1, 2].map(|k| spot.point[k] + out[k] * bottom),
            ..turn
        },
        generator: Generator::Cylinder {
            diameter_mm,
            height_mm: top - bottom,
            wall_mm: None,
        },
    };

    let mut parts = match generator {
        Generator::Boolean {
            operation: BooleanOperation::Difference,
            parts,
            ..
        } => parts,
        generator => vec![Part {
            name: name.into(),
            transform: Transform::IDENTITY,
            generator,
        }],
    };
    parts.extend((0..repeat).map(|k| {
        let half = TAU * f64::from(k) / f64::from(repeat) / 2.0;
        let around = Transform {
            rotation_quaternion: [0.0, half.sin(), 0.0, half.cos()],
            ..Transform::IDENTITY
        };
        Part {
            transform: around.compose(&hole.transform),
            ..hole.clone()
        }
    }));
    Ok(Generator::Boolean {
        operation: BooleanOperation::Difference,
        trim_inside: true,
        parts,
    })
}

/// +Y축이 `direction`을 향하게 하는 회전.
fn upright_to([x, y, z]: [f64; 3]) -> Transform {
    // Y × direction = [z, 0, -x]
    let q = if y > -0.999_999 {
        [z, 0.0, -x, 1.0 + y]
    } else {
        [1.0, 0.0, 0.0, 0.0]
    };
    let norm = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    Transform {
        rotation_quaternion: q.map(|v| v / norm),
        ..Transform::IDENTITY
    }
}
