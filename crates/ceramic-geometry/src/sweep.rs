use crate::{positive, segments, GeometryError, TriangleMesh};
use std::f64::consts::TAU;

/// XY 평면 위의 열린 경로를 따라 원형 단면을 밀어 양 끝이 막힌 관을 만든다.
///
/// 경로가 급하게 꺾이거나 스스로 만나는 경우의 자기교차는 검사하지 않는다.
pub fn tube(path: &[[f64; 2]], radius: f64, radial: u32) -> Result<TriangleMesh, GeometryError> {
    positive(radius, "단면 반지름")?;
    segments(radial)?;
    if path.len() < 2 {
        return Err(GeometryError::InvalidProfile(
            "경로 점이 2개 이상 필요합니다",
        ));
    }
    if path.iter().flatten().any(|v| !v.is_finite()) {
        return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
    }

    let mut mesh = TriangleMesh::default();
    for i in 0..path.len() {
        let before = path[i.saturating_sub(1)];
        let after = path[(i + 1).min(path.len() - 1)];
        let (dx, dy) = (after[0] - before[0], after[1] - before[1]);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return Err(GeometryError::InvalidProfile("경로 방향을 정할 수 없는 점"));
        }
        // 접선 T에 대해 N = Z × T, B = Z
        let (nx, ny) = (-dy / length, dx / length);
        let [px, py] = path[i];
        mesh.positions.extend((0..radial).map(|j| {
            let (sin, cos) = (TAU * j as f64 / radial as f64).sin_cos();
            [px + radius * cos * nx, py + radius * cos * ny, radius * sin]
        }));
    }

    let last = (path.len() as u32 - 1) * radial;
    let start_center = mesh.positions.len() as u32;
    let end_center = start_center + 1;
    for p in [path[0], path[path.len() - 1]] {
        mesh.positions.push([p[0], p[1], 0.0]);
    }
    for j in 0..radial {
        let k = (j + 1) % radial;
        for a in (0..last).step_by(radial as usize) {
            let b = a + radial;
            mesh.indices.push([a + j, a + k, b + j]);
            mesh.indices.push([a + k, b + k, b + j]);
        }
        mesh.indices.push([start_center, k, j]);
        mesh.indices.push([end_center, last + j, last + k]);
    }
    Ok(mesh)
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
    fn rejects_invalid_paths() {
        assert!(tube(&[[0.0, 0.0]], 5.0, 16).is_err());
        assert!(tube(&[[1.0, 1.0], [1.0, 1.0]], 5.0, 16).is_err());
        assert!(tube(&[[0.0, 0.0], [1.0, 0.0]], -1.0, 16).is_err());
    }
}
