use crate::curve::smooth;
use crate::loft::{fan, loft};
use crate::polygon::is_simple;
use crate::{positive, segments, GeometryError, TriangleMesh};
use std::f64::consts::TAU;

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

fn sweep(
    path: &[[f64; 2]],
    width: f64,
    thickness: f64,
    radial: u32,
) -> Result<TriangleMesh, GeometryError> {
    positive(width, "단면 폭")?;
    positive(thickness, "단면 두께")?;
    segments(radial)?;
    let rings = along(path, |_| [thickness / 2.0, width / 2.0], radial)?;
    Ok(loft(&rings, &fan(radial)))
}

/// 경로의 점마다 진행 방향.
pub(crate) fn tangents(path: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, GeometryError> {
    if path.len() < 2 {
        return Err(GeometryError::InvalidProfile(
            "경로 점이 2개 이상 필요합니다",
        ));
    }
    if path.iter().flatten().any(|v| !v.is_finite()) {
        return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
    }
    (0..path.len())
        .map(|i| {
            let before = path[i.saturating_sub(1)];
            let after = path[(i + 1).min(path.len() - 1)];
            let (dx, dy) = (after[0] - before[0], after[1] - before[1]);
            let length = dx.hypot(dy);
            if length == 0.0 {
                return Err(GeometryError::InvalidProfile("경로 방향을 정할 수 없는 점"));
            }
            Ok([dx / length, dy / length])
        })
        .collect()
}

/// 경로에 수직인 타원 고리들. `half`는 점마다 경로에 수직인 방향과 Z 방향의 반지름이다.
pub(crate) fn along(
    path: &[[f64; 2]],
    half: impl Fn(usize) -> [f64; 2],
    radial: u32,
) -> Result<Vec<Vec<[f64; 3]>>, GeometryError> {
    let mut rings = Vec::with_capacity(path.len());
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, (&[px, py], [tx, ty])) in path.iter().zip(tangents(path)?).enumerate() {
        // 접선 T에 대해 N = Z × T, B = Z
        let (nx, ny) = (-ty, tx);
        let [a, b] = half(i);
        left.push([px + a * nx, py + a * ny]);
        right.push([px - a * nx, py - a * ny]);
        rings.push(
            (0..radial)
                .map(|j| {
                    let (sin, cos) = (TAU * j as f64 / radial as f64).sin_cos();
                    [px + a * cos * nx, py + a * cos * ny, b * sin]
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
    Ok(rings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::spans;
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
