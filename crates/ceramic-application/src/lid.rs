//! 기물의 입구를 재서 맞는 뚜껑 만들기.

use crate::join::placed;
use crate::model::foundation;
use crate::surface::bent_body;
use crate::AppError;
use ceramic_domain::{Generator, Opening, Plan, Touch, Transform};
use ceramic_geometry::Probe;

/// `vessel`의 입구에 맞는 뚜껑과, 기물을 기준으로 얹을 자리.
///
/// `existing`을 주면 두께와 틈 같은 나머지 값은 지키고 크기만 다시 맞춘다.
pub(crate) fn fit_lid(
    vessel: &Generator,
    touch: Option<&Touch>,
    existing: Option<&Generator>,
) -> Result<(Generator, Transform), AppError> {
    let (pot, placement) = body(vessel);
    let mesh = placed(bent_body(vessel, touch)?, &placement.inverse());
    let square = match foundation(pot) {
        Generator::Box {
            wall_mm: Some(_), ..
        } => true,
        Generator::Tray { plan, .. }
        | Generator::Coil {
            plan: Some(plan), ..
        } => match *plan {
            // 코일은 모서리가 각지게 꺾이지 않는다.
            Plan::Rectangle { corner_mm: 0.0, .. }
                if matches!(foundation(pot), Generator::Tray { .. }) =>
            {
                true
            }
            Plan::Ellipse { width_mm, depth_mm } if width_mm == depth_mm => false,
            _ => {
                return Err(AppError::Invalid(
                    "뚜껑은 입구가 원이거나 모서리가 각진 사각형인 기물에만 맞출 수 있습니다"
                        .into(),
                ))
            }
        },
        Generator::Freeform { .. } => {
            return Err(AppError::Invalid(
                "자유형 기물은 입구가 둥글거나 평평하지 않아 뚜껑을 맞출 수 없습니다".into(),
            ))
        }
        _ => false,
    };
    // 턱이 칸막이에 걸리지 않게 할 깊이
    let headroom = match foundation(pot) {
        Generator::Tray {
            height_mm,
            dividers: Some(dividers),
            ..
        } if !dividers.cuts.is_empty() => height_mm - dividers.height_mm - 1.0,
        _ => f64::INFINITY,
    };
    if headroom < 2.0 {
        return Err(AppError::Invalid(
            "칸막이가 입구와 가까워 뚜껑의 턱이 들어갈 자리가 없습니다. 칸막이를 낮춰 주세요"
                .into(),
        ));
    }
    let probe = Probe::new(&mesh);
    let measure = |depth: f64| {
        probe.mouth(depth, square).ok_or_else(|| {
            AppError::Invalid("입구를 찾지 못했습니다. 위가 열린 기물을 골라 주세요".into())
        })
    };
    let round = |v: f64| (v * 10.0).round() / 10.0;

    let not_lid = || AppError::Invalid("뚜껑이 아닌 객체입니다".into());
    let mut lid = match existing.map(|lid| body(lid).0) {
        Some(lid @ Generator::Lid { .. }) => lid.clone(),
        Some(_) => return Err(not_lid()),
        None => {
            let mouth = measure(1.0)?;
            let narrow = mouth.size[0].min(mouth.size[1]);
            Generator::Lid {
                opening: Opening::Round { diameter_mm: 0.0 },
                overhang_mm: 0.0,
                thickness_mm: round(mouth.wall.clamp(3.0, 8.0)),
                flange_mm: round((narrow * 0.12).clamp(5.0, 15.0)),
                clearance_mm: 1.0,
                knob_mm: Some(round((narrow * 0.3).clamp(12.0, 32.0))),
            }
        }
    };
    let Generator::Lid {
        opening,
        overhang_mm,
        flange_mm,
        ..
    } = &mut lid
    else {
        unreachable!("위에서 뚜껑만 남겼다")
    };
    *flange_mm = flange_mm.min(headroom);
    let mouth = measure(*flange_mm)?;
    // 턱은 가장 좁은 곳에 맞추고, 판은 입술 바깥 가장자리까지 덮는다.
    let cover = if square {
        mouth.wall
    } else {
        mouth.outer - mouth.size[0] / 2.0
    };
    *overhang_mm = round(cover.max(1.0));
    *opening = if square {
        Opening::Rectangle {
            width_mm: round(mouth.size[0]),
            depth_mm: round(mouth.size[1]),
        }
    } else {
        Opening::Round {
            diameter_mm: round(mouth.size[0]),
        }
    };
    let seat = Transform {
        position: [mouth.center[0], mouth.top, mouth.center[1]],
        ..Transform::IDENTITY
    };
    let generator = match existing {
        Some(old) => with_lid(old, lid).ok_or_else(not_lid)?,
        None => lid,
    };
    Ok((generator, placement.compose(&seat)))
}

/// 구멍을 낸 뚜껑이면 안에 든 뚜껑만 바꾼다. 뚜껑이 아니면 `None`.
fn with_lid(generator: &Generator, lid: Generator) -> Option<Generator> {
    match generator {
        Generator::Lid { .. } => Some(lid),
        Generator::Boolean { parts, .. } => {
            let inner = with_lid(&parts[0].generator, lid)?;
            let mut next = generator.clone();
            if let Generator::Boolean { parts, .. } = &mut next {
                parts[0].generator = inner;
            }
            Some(next)
        }
        _ => None,
    }
}

/// 손잡이, 물대, 구멍을 뺀 몸통. 입구를 잴 때 방해되지 않게 한다.
pub(crate) fn body(generator: &Generator) -> (&Generator, Transform) {
    match generator {
        Generator::Boolean { parts, .. } => {
            let (inner, transform) = body(&parts[0].generator);
            (inner, parts[0].transform.compose(&transform))
        }
        other => (other, Transform::IDENTITY),
    }
}
