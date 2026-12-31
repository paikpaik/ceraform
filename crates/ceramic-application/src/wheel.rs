//! 물레 기물의 단면, 치수 맞추기, 1:1 단면 도안.

use crate::model::foundation;
use crate::{AppError, Basis};
use ceramic_domain::{Clay, Generator};
use ceramic_geometry::{self as geo, hatch, Align, Drawing, Line, Wheel, WheelLip, WheelSpec};
use serde::{Deserialize, Serialize};

/// 직접 고치기 시작할 때 안쪽 선에 놓는 점의 수
const INNER_POINTS: usize = 6;

fn not_wheel<T>() -> Result<T, AppError> {
    Err(AppError::Invalid("물레로 만든 기물이 아닙니다".into()))
}

fn spec(generator: &Generator) -> Result<WheelSpec<'_>, AppError> {
    let Generator::Wheel {
        outer,
        inner,
        wall_mm,
        floor_mm,
        corner_mm,
        foot,
        lip,
        ..
    } = generator
    else {
        return not_wheel();
    };
    Ok(WheelSpec {
        outer,
        inner: inner.as_deref(),
        wall: *wall_mm,
        floor: *floor_mm,
        corner: *corner_mm,
        foot: foot.map(|f| geo::Foot {
            diameter: f.diameter_mm,
            height: f.height_mm,
            width: f.width_mm,
        }),
        lip: WheelLip {
            roundness: lip.roundness,
            tilt: lip.tilt_deg,
        },
    })
}

pub(crate) fn section_of(generator: &Generator) -> Result<Wheel, AppError> {
    Ok(geo::wheel(&spec(generator)?)?)
}

/// 굽을 깎기 전의 기물. 안쪽은 완성품과 같다.
pub(crate) fn thrown_of(generator: &Generator) -> Result<Wheel, AppError> {
    let spec = spec(generator)?;
    let finished = geo::wheel(&spec)?;
    if spec.foot.is_none() {
        return Ok(finished);
    }
    Ok(geo::wheel(&WheelSpec {
        foot: None,
        floor: finished.floor,
        ..spec
    })?)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelSection {
    /// 회전축에서 시작해 회전축에서 끝나는 단면 윤곽 `[반지름, 높이]`
    pub profile: Vec<[f64; 2]>,
    /// 안쪽 선을 직접 고치기 시작할 때 쓰는 점. 아래에서 위로.
    pub inner: Vec<[f64; 2]>,
    pub height_mm: f64,
    pub rim_mm: f64,
    /// 입술보다 넓은 몸통이 있을 때만 있다.
    pub belly: Option<Belly>,
    /// 바닥에 닿는 부분의 바깥지름
    pub base_mm: f64,
    /// 가운데 바닥 두께
    pub floor_mm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Belly {
    pub diameter_mm: f64,
    pub height_mm: f64,
}

fn belly(wheel: &Wheel) -> Option<Belly> {
    let (diameter_mm, height_mm) = wheel.widest();
    let distinct = diameter_mm > wheel.rim + 1.0 && diameter_mm > wheel.base + 1.0;
    distinct.then_some(Belly {
        diameter_mm,
        height_mm,
    })
}

pub fn wheel_section(generator: &Generator) -> Result<WheelSection, AppError> {
    generator.validate()?;
    let wheel = section_of(generator)?;
    let round = |p: [f64; 2]| p.map(|v| (v * 100.0).round() / 100.0);
    let mut inner: Vec<_> = wheel
        .inner_control(INNER_POINTS)
        .into_iter()
        .map(round)
        .collect();
    inner[0][1] = wheel.floor;
    Ok(WheelSection {
        height_mm: wheel.height(),
        rim_mm: wheel.rim,
        belly: belly(&wheel),
        base_mm: wheel.base,
        floor_mm: wheel.floor - wheel.recess,
        inner,
        profile: wheel.profile,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WheelMeasure {
    Height,
    Rim,
    Belly,
    Base,
}

fn read(wheel: &Wheel, measure: WheelMeasure) -> Option<f64> {
    match measure {
        WheelMeasure::Height => Some(wheel.height()),
        WheelMeasure::Rim => Some(wheel.rim),
        WheelMeasure::Base => Some(wheel.base),
        WheelMeasure::Belly => belly(wheel).map(|b| b.diameter_mm),
    }
}

/// 실제로 잰 치수가 `target`이 되도록 바깥 선(직접 고친 안쪽 선이 있으면 함께)을 고친다. 다른 치수는 지킨다.
///
/// 입술의 둥글기와 기울기 때문에 점의 좌표와 잰 값이 조금 달라, 고치고 다시 재기를 되풀이한다.
pub fn fit_wheel(
    generator: &Generator,
    measure: WheelMeasure,
    target: f64,
) -> Result<Generator, AppError> {
    use WheelMeasure::{Base, Belly, Height, Rim};
    generator.validate()?;
    let start = section_of(generator)?;
    // 맨 앞의 치수는 반드시 맞춘다.
    let mut goals = vec![(measure, target)];
    for other in [Height, Rim, Base, Belly] {
        if other != measure {
            goals.extend(read(&start, other).map(|now| (other, now)));
        }
    }
    converge(generator, &goals)?.ok_or_else(|| {
        AppError::Invalid(
            "이 모양에서는 그 치수로 맞출 수 없습니다. 바깥 선의 점을 옮겨 주세요".into(),
        )
    })
}

/// 두께나 입술만 바꾼 `after`의 치수를 바꾸기 전과 같게 맞춘다. 선이나 굽도 바꿨으면 그대로 둔다.
///
/// 입술이 달라지면 가장 높은 곳과 넓은 곳이 옮겨 가서, 그냥 두면 정해 둔 높이와 입구가 밀린다.
pub fn keep_wheel_sizes(before: &Generator, after: &Generator) -> Result<Generator, AppError> {
    use WheelMeasure::{Base, Belly, Height, Rim};
    before.validate()?;
    after.validate()?;
    let (old, new) = (spec(before)?, spec(after)?);
    if (old.outer, old.inner, old.foot) != (new.outer, new.inner, new.foot) {
        return Ok(after.clone());
    }
    let start = section_of(before)?;
    let goals: Vec<_> = [Height, Rim, Base, Belly]
        .into_iter()
        .filter_map(|m| Some((m, read(&start, m)?)))
        .collect();
    Ok(converge(after, &goals)?.unwrap_or_else(|| after.clone()))
}

/// 잰 치수가 `goals`가 되도록 고친다. 첫째 치수를 맞추지 못하면 None.
fn converge(
    generator: &Generator,
    goals: &[(WheelMeasure, f64)],
) -> Result<Option<Generator>, AppError> {
    let first = goals[0].0;
    let mut next = generator.clone();
    let mut fitted = None;
    for _ in 0..40 {
        let wheel = section_of(&next)?;
        // 몸통이 입구보다 좁아지는 등 사라진 치수는 맞추지 않는다.
        let errors: Vec<_> = goals
            .iter()
            .filter_map(|&(m, goal)| Some((m, goal, goal - read(&wheel, m)?)))
            .collect();
        let settled = |error: f64| error.abs() < 1e-4;
        if errors.iter().any(|&(m, _, e)| m == first && settled(e)) {
            fitted = Some(next.clone());
            if errors.iter().all(|&(_, _, e)| settled(e)) {
                break;
            }
        }
        for (m, goal, error) in errors {
            if !settled(error) {
                adjust(&mut next, &wheel, m, goal, error)?;
            }
        }
    }
    Ok(fitted)
}

/// `measure`로 잰 값이 `error`만큼 커지도록 선을 옮긴다.
fn adjust(
    generator: &mut Generator,
    wheel: &Wheel,
    measure: WheelMeasure,
    goal: f64,
    error: f64,
) -> Result<(), AppError> {
    let Generator::Wheel {
        outer, inner, foot, ..
    } = generator
    else {
        return not_wheel();
    };
    let bottom = outer[0][1];
    if measure == WheelMeasure::Height {
        let top = outer[outer.len() - 1][1];
        let new_top = top + error;
        let stretch = |points: &mut Vec<[f64; 2]>, from: f64| {
            if new_top <= from {
                return Err(AppError::Invalid("높이가 바닥 두께보다 낮습니다".into()));
            }
            for p in points {
                p[1] = from + (p[1] - from) * (new_top - from) / (top - from);
            }
            Ok(())
        };
        stretch(outer, bottom)?;
        // 바닥 두께는 지키고 벽만 늘인다.
        if let Some(points) = inner {
            stretch(points, points[0][1])?;
        }
        return Ok(());
    }
    if let (WheelMeasure::Base, Some(foot)) = (measure, foot.as_mut()) {
        // 바닥이 굽보다 좁으면 다음 번에 바깥 선도 함께 넓힌다.
        if foot.diameter_mm != goal {
            foot.diameter_mm = goal;
            return Ok(());
        }
    }
    let (height, (_, widest), has_belly) = (wheel.height(), wheel.widest(), belly(wheel).is_some());
    // 고치는 곳에서 1이고 다른 치수를 재는 곳에서 0인 비율
    let share = |y: f64| {
        let t = match measure {
            WheelMeasure::Rim if has_belly => (y - widest) / (height - widest),
            WheelMeasure::Base if has_belly => 1.0 - y / widest,
            WheelMeasure::Rim => y / height,
            WheelMeasure::Base => 1.0 - y / height,
            _ if y > widest => (height - y) / (height - widest),
            _ => y / widest,
        };
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for p in outer.iter_mut().chain(inner.iter_mut().flatten()) {
        p[0] += error / 2.0 * share(p[1] - bottom);
    }
    Ok(())
}

/// 왼쪽은 겉모습, 오른쪽은 단면인 실제 크기 도안과, 물레질하면서 대어 볼 바깥 형판.
pub fn wheel_drawings(
    generator: &Generator,
    basis: Basis,
    clay: &Clay,
) -> Result<Vec<Drawing>, AppError> {
    generator.validate()?;
    let base = foundation(generator);
    let wheel = section_of(base)?;
    let k = basis.scale(clay);
    Ok(vec![
        section_drawing(&wheel, k, 1.0),
        gauge_drawing(&wheel, k),
    ])
}

/// 치수는 `k`를 곱해 적고, 그림은 그 크기를 다시 `shown`배로 그린다.
pub(crate) fn section_drawing(wheel: &Wheel, k: f64, shown: f64) -> Drawing {
    let real = k;
    let k = real * shown;
    // 도면은 y가 아래로 증가한다.
    let place = |side: f64| move |p: &[f64; 2]| [side * p[0] * k, -p[1] * k];
    let half = |points: &[[f64; 2]], side: f64| points.iter().map(place(side)).collect::<Vec<_>>();
    let mut d = Drawing::default();
    let (height, (widest, widest_at)) = (wheel.height(), wheel.widest());
    let (h, w) = (height * k, widest / 2.0 * k);

    // 오른쪽: 단면
    let section = half(&wheel.profile, 1.0);
    for line in hatch(&section, 2.0) {
        d.path(Line::Thin, line);
    }
    d.polygon(Line::Edge, section);
    // 왼쪽: 겉모습
    let outline = half(&wheel.silhouette, -1.0);
    let (ground, top) = (outline[0], outline[outline.len() - 1]);
    d.path(Line::Edge, [ground, [0.0, ground[1]]]);
    d.path(Line::Edge, [top, [0.0, top[1]]]);
    if wheel.recess > 0.0 {
        let step = wheel
            .silhouette
            .windows(2)
            .find(|s| (s[0][1] - wheel.recess).abs() < 1e-9 && (s[1][1] - s[0][1]).abs() < 1e-9);
        if let Some(step) = step {
            let edge = step[1][0].max(step[0][0]);
            d.path(
                Line::Thin,
                half(&[[edge, wheel.recess], [0.0, wheel.recess]], -1.0),
            );
        }
        // 깎아 낼 부분
        let mut cut = vec![[0.0, 0.0]];
        cut.extend(wheel.thrown.iter().take_while(|p| p[1] <= wheel.recess));
        d.path(Line::Guide, half(&cut, 1.0));
        cut[0][0] = wheel.base / 2.0;
        d.path(Line::Guide, half(&cut, -1.0));
    }
    d.path(Line::Edge, outline);
    d.path(Line::Axis, [[0.0, -h - 4.0], [0.0, 4.0]]);

    let label = |name: &str, value: f64| format!("{name} {:.1}", value * real);
    let across = |d: &mut Drawing, y: f64, from: f64, name: &str, diameter: f64| {
        let r = diameter / 2.0 * k;
        for x in [-r, r] {
            d.path(Line::Thin, [[x, from], [x, y + y.signum()]]);
        }
        d.dimension([-r, y], [r, y], Align::Middle, label(name, diameter));
    };
    across(&mut d, -h - 9.0, -h - 1.0, "입구", wheel.rim);
    let name = if wheel.recess > 0.0 { "굽" } else { "바닥" };
    across(&mut d, 10.0, 1.0, name, wheel.base);
    if belly(wheel).is_some() {
        across(&mut d, 18.0, -widest_at * k, "몸통", widest);
    }

    let x = w + 9.0;
    d.path(Line::Thin, [[top[0].abs() + 1.0, -h], [x + 1.0, -h]]);
    d.path(Line::Thin, [[ground[0].abs() + 1.0, 0.0], [x + 1.0, 0.0]]);
    d.dimension([x, 0.0], [x, -h], Align::Start, label("높이", height));
    if belly(wheel).is_some() {
        let y = -widest_at * k;
        d.path(Line::Thin, [[-w - 1.0, y], [-x - 1.0, y]]);
        d.path(Line::Thin, [[ground[0] - 1.0, 0.0], [-x - 1.0, 0.0]]);
        d.dimension([-x, 0.0], [-x, y], Align::End, label("배", widest_at));
    } else if wheel.recess > 0.0 {
        let y = -wheel.recess * k;
        d.path(Line::Thin, [[ground[0] - 1.0, y], [-x - 1.0, y]]);
        d.path(Line::Thin, [[ground[0] - 1.0, 0.0], [-x - 1.0, 0.0]]);
        d.dimension(
            [-x, 0.0],
            [-x, y],
            Align::End,
            label("굽 높이", wheel.recess),
        );
    }

    // 두께는 안쪽 빈 곳에 적는다.
    let floor = [wheel.recess, wheel.floor].map(|y| [3.0, -y * k]);
    d.dimension(floor[0], floor[1], Align::Start, "");
    let text = label("바닥", wheel.floor - wheel.recess);
    d.text([4.0, floor[1][1] - 1.5], Align::Start, text);
    let depth = height - wheel.floor;
    // 얕거나 작게 그린 기물에서는 글자가 겹치지 않는 자리에만 적는다.
    let mut below = floor[1][1] - 1.5;
    for t in [0.35, 0.65, 0.9] {
        let (wall, inside, on) = wheel.wall_at(wheel.floor + depth * t);
        let [a, b] = [inside, on].map(|p| place(1.0)(&p));
        if below - a[1] < Drawing::TEXT_MM + 1.5 {
            continue;
        }
        below = a[1];
        d.path(Line::Thin, [a, b]);
        let text = label("벽", wall);
        d.path(Line::Thin, [a, [a[0] - 4.0, a[1]]]);
        d.text([a[0] - 4.5, a[1] + 1.0], Align::End, text);
    }
    d.captions = vec!["단면 도안: 왼쪽은 겉모습, 오른쪽은 단면".into()];
    if wheel.recess > 0.0 {
        d.captions
            .push("점선: 굽을 깎기 전에 물레에서 뽑는 모양".into());
    }
    d
}

/// 기물 바깥에 대어 곡선을 확인하는 판. 왼쪽 변이 기물의 바깥 선이다.
fn gauge_drawing(wheel: &Wheel, k: f64) -> Drawing {
    const GRIP_MM: f64 = 25.0;
    let mut outline: Vec<_> = wheel.thrown.iter().map(|p| [p[0] * k, -p[1] * k]).collect();
    let (bottom, top) = (outline[0], outline[outline.len() - 1]);
    let back = outline.iter().map(|p| p[0]).fold(0.0, f64::max) + GRIP_MM;
    let highest = outline.iter().map(|p| p[1]).fold(top[1], f64::min);
    outline.extend([[back, highest], [back, bottom[1]]]);
    let mut d = Drawing::default();
    d.polygon(Line::Cut, outline);
    d.text([back - 2.0, bottom[1] - 2.0], Align::End, "바닥");
    let size = d.bounds().1;
    d.captions = vec![
        format!("바깥 형판 · {:.1} × {:.1} mm", size[0], size[1]),
        "두꺼운 종이로 오려 바닥을 맞추고 기물 바깥에 대어 곡선을 확인하세요".into(),
    ];
    d
}
