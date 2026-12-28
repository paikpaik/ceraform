use crate::loft::{fan, loft};
use crate::polygon::is_simple;
use crate::{positive, segments, GeometryError, TriangleMesh};
use std::f64::consts::TAU;

const STEPS_PER_SPAN: usize = 12;
const HANDLE_RADIAL: u32 = 32;

/// XY 평면 위의 열린 경로를 따라 원형 단면을 밀어 양 끝이 막힌 관을 만든다.
pub fn tube(path: &[[f64; 2]], radius: f64, radial: u32) -> Result<TriangleMesh, GeometryError> {
    sweep(path, 2.0 * radius, 2.0 * radius, radial)
}

/// XY 평면의 제어점을 부드럽게 잇는 타원 단면 손잡이.
///
/// `width`는 Z 방향 폭, `thickness`는 경로에 수직인 방향의 두께다.
pub fn handle(
    control: &[[f64; 2]],
    width: f64,
    thickness: f64,
) -> Result<TriangleMesh, GeometryError> {
    if control.windows(2).any(|w| w[0] == w[1]) {
        return Err(GeometryError::InvalidProfile("경로에 연속으로 겹친 점"));
    }
    sweep(&smooth(control), width, thickness, HANDLE_RADIAL)
}

/// 제어점을 잇는 곡선을 잘게 나눈 경로.
fn smooth(control: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let Some(&last) = control.last() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(control.len() * STEPS_PER_SPAN);
    for [a, b, c, d] in spans(control) {
        out.extend((0..STEPS_PER_SPAN).map(|s| {
            let t = s as f64 / STEPS_PER_SPAN as f64;
            let u = 1.0 - t;
            [0, 1].map(|k| {
                u * u * u * a[k]
                    + 3.0 * u * u * t * b[k]
                    + 3.0 * u * t * t * c[k]
                    + t * t * t * d[k]
            })
        }));
    }
    out.push(last);
    out
}

/// 모든 점을 지나는 centripetal Catmull-Rom 곡선의 베지어 구간.
///
/// 점 간격이 고르지 않아도 곡선이 꼬이지 않는다. 화면의 `curve.ts`와 같은 식이어야 한다.
fn spans(points: &[[f64; 2]]) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
    let middle = |a: [f64; 2], b: [f64; 2]| [0, 1].map(|k| (a[k] + b[k]) / 2.0);
    (0..points.len() - 1).map(move |i| {
        let (from, to) = (points[i], points[i + 1]);
        let start = i.checked_sub(1).map(|j| control_point(points[j], from, to));
        let end = points.get(i + 2).map(|&p| control_point(p, to, from));
        [
            from,
            start.unwrap_or_else(|| middle(from, end.unwrap_or(to))),
            end.unwrap_or_else(|| middle(to, start.unwrap_or(from))),
            to,
        ]
    })
}

/// `near`에서 `far`로 가는 구간의 `near` 쪽 조절점. `outer`는 반대편 이웃이다.
fn control_point(outer: [f64; 2], near: [f64; 2], far: [f64; 2]) -> [f64; 2] {
    let gap = |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]).sqrt();
    let (a, b) = (gap(outer, near), gap(near, far));
    [0, 1].map(|k| {
        (a * a * far[k] - b * b * outer[k] + (2.0 * a * a + 3.0 * a * b + b * b) * near[k])
            / (3.0 * a * (a + b))
    })
}

fn sweep(
    path: &[[f64; 2]],
    width: f64,
    thickness: f64,
    radial: u32,
) -> Result<TriangleMesh, GeometryError> {
    positive(width, "단면 폭")?;
    positive(thickness, "단면 두께")?;
    segments(radial)?;
    if path.len() < 2 {
        return Err(GeometryError::InvalidProfile(
            "경로 점이 2개 이상 필요합니다",
        ));
    }
    if path.iter().flatten().any(|v| !v.is_finite()) {
        return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
    }

    let mut rings = Vec::with_capacity(path.len());
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, &[px, py]) in path.iter().enumerate() {
        let before = path[i.saturating_sub(1)];
        let after = path[(i + 1).min(path.len() - 1)];
        let (dx, dy) = (after[0] - before[0], after[1] - before[1]);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return Err(GeometryError::InvalidProfile("경로 방향을 정할 수 없는 점"));
        }
        // 접선 T에 대해 N = Z × T, B = Z
        let (nx, ny) = (-dy / length, dx / length);
        let half = thickness / 2.0;
        left.push([px + half * nx, py + half * ny]);
        right.push([px - half * nx, py - half * ny]);
        rings.push(
            (0..radial)
                .map(|j| {
                    let (sin, cos) = (TAU * j as f64 / radial as f64).sin_cos();
                    [
                        px + half * cos * nx,
                        py + half * cos * ny,
                        width / 2.0 * sin,
                    ]
                })
                .collect::<Vec<_>>(),
        );
    }
    // 옆에서 본 윤곽이 겹치지 않으면 관도 스스로 만나지 않는다.
    right.reverse();
    left.extend(right);
    if !is_simple(&left) {
        return Err(GeometryError::InvalidProfile(
            "경로가 두께에 비해 급하게 꺾이거나 스스로 겹칩니다",
        ));
    }
    Ok(loft(&rings, &fan(radial)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn straight_and_curved_tubes_are_closed() {
        let straight = tube(&[[0.0, 0.0], [50.0, 0.0]], 5.0, 64).unwrap();
        assert_eq!(straight.validate(), Ok(()));
        let expected = PI * 25.0 * 50.0;
        assert!((straight.volume() / expected - 1.0).abs() < 0.01);

        let arc: Vec<_> = (0..=32)
            .map(|i| {
                let a = PI * i as f64 / 32.0;
                [30.0 * a.sin(), 25.0 * a.cos()]
            })
            .collect();
        assert_eq!(tube(&arc, 6.0, 32).unwrap().validate(), Ok(()));
    }

    #[test]
    fn handle_passes_through_control_points() {
        let control = [[0., 25.], [28., 22.], [30., -10.], [0., -25.]];
        let path = smooth(&control);
        for point in control {
            assert!(path
                .iter()
                .any(|p| (p[0] - point[0]).hypot(p[1] - point[1]) < 1e-9));
        }
        let mesh = handle(&control, 16.0, 8.0).unwrap();
        assert_eq!(mesh.validate(), Ok(()));
        let half_width = mesh.positions.iter().map(|p| p[2]).fold(0.0, f64::max);
        assert!((half_width - 8.0).abs() < 1e-9);
    }

    #[test]
    fn adding_a_point_on_the_curve_keeps_the_handle_valid() {
        let control = vec![[0., 25.2], [34., 23.], [29., -10.1], [0., -25.2]];
        let volume = handle(&control, 14.0, 7.0).unwrap().volume();
        for (i, [a, b, c, d]) in spans(&control).enumerate() {
            let middle = [0, 1].map(|k| ((a[k] + 3.0 * b[k] + 3.0 * c[k] + d[k]) / 8.0).round());
            let mut more = control.clone();
            more.insert(i + 1, middle);
            let changed = handle(&more, 14.0, 7.0).unwrap().volume();
            assert!((changed / volume - 1.0).abs() < 0.05);
        }
        // 점이 둘뿐이면 직선
        let straight = smooth(&[[0., 0.], [12., 6.]]);
        assert!(straight.iter().all(|p| (p[0] - 2.0 * p[1]).abs() < 1e-9));
    }

    #[test]
    fn rejects_invalid_paths() {
        assert!(tube(&[[0.0, 0.0]], 5.0, 16).is_err());
        assert!(tube(&[[1.0, 1.0], [1.0, 1.0]], 5.0, 16).is_err());
        assert!(tube(&[[0.0, 0.0], [1.0, 0.0]], -1.0, 16).is_err());
        assert!(handle(&[], 16.0, 8.0).is_err());
        // 두께보다 급한 꺾임, 스스로 교차하는 경로
        assert!(handle(&[[0., 2.], [6., 0.], [0., -2.]], 16.0, 8.0).is_err());
        assert!(handle(&[[0., 0.], [60., 40.], [60., 0.], [0., 40.]], 16.0, 8.0).is_err());
    }
}
