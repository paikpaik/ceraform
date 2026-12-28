use crate::{positive, segments, GeometryError, TriangleMesh, MAX_SEGMENTS};
use std::f64::consts::TAU;

enum Ring {
    Pole(u32),
    Circle(u32),
}

/// `[반지름, 높이]` 단면을 Y축으로 회전해 닫힌 솔리드를 만든다.
///
/// 단면은 바닥의 축 위에서 시작해 바깥쪽을 지나 축 위에서 끝나야 한다.
/// 단면의 자기교차는 검사하지 않는다.
pub fn revolve(profile: &[[f64; 2]], radial: u32) -> Result<TriangleMesh, GeometryError> {
    segments(radial)?;
    if profile.len() < 3 {
        return Err(GeometryError::InvalidProfile("점이 3개 이상 필요합니다"));
    }
    if profile.iter().flatten().any(|v| !v.is_finite()) {
        return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
    }
    let last = profile.len() - 1;
    if profile[0][0] != 0.0 || profile[last][0] != 0.0 {
        return Err(GeometryError::InvalidProfile(
            "양 끝점이 회전축 위에 있어야 합니다",
        ));
    }
    if profile[1..last].iter().any(|p| p[0] <= 0.0) {
        return Err(GeometryError::InvalidProfile(
            "중간 점의 반지름은 0보다 커야 합니다",
        ));
    }
    if profile.windows(2).any(|w| w[0] == w[1]) {
        return Err(GeometryError::InvalidProfile("연속으로 겹친 점"));
    }

    let mut mesh = TriangleMesh::default();
    let rings: Vec<Ring> = profile
        .iter()
        .map(|&[r, h]| {
            let start = mesh.positions.len() as u32;
            if r == 0.0 {
                mesh.positions.push([0.0, h, 0.0]);
                Ring::Pole(start)
            } else {
                mesh.positions.extend((0..radial).map(|j| {
                    let a = TAU * j as f64 / radial as f64;
                    [r * a.cos(), h, r * a.sin()]
                }));
                Ring::Circle(start)
            }
        })
        .collect();

    for pair in rings.windows(2) {
        for j in 0..radial {
            let k = (j + 1) % radial;
            match (&pair[0], &pair[1]) {
                (&Ring::Pole(p), &Ring::Circle(b)) => mesh.indices.push([p, b + j, b + k]),
                (&Ring::Circle(a), &Ring::Pole(p)) => mesh.indices.push([a + j, p, a + k]),
                (&Ring::Circle(a), &Ring::Circle(b)) => {
                    mesh.indices.push([a + j, b + j, a + k]);
                    mesh.indices.push([a + k, b + j, b + k]);
                }
                (Ring::Pole(_), Ring::Pole(_)) => unreachable!("중간 점은 축 위에 있을 수 없다"),
            }
        }
    }

    if mesh.volume() <= 0.0 {
        return Err(GeometryError::InvalidProfile("단면 방향이 반대입니다"));
    }
    Ok(mesh)
}

/// 바닥이 y=0인 속이 찬 원통.
pub fn cylinder(
    radius: f64,
    height: f64,
    radial: u32,
    vertical: u32,
) -> Result<TriangleMesh, GeometryError> {
    positive(radius, "반지름")?;
    positive(height, "높이")?;
    if !(1..=MAX_SEGMENTS).contains(&vertical) {
        return Err(GeometryError::InvalidSegments);
    }
    let mut profile = vec![[0.0, 0.0]];
    profile.extend((0..=vertical).map(|i| [radius, height * i as f64 / vertical as f64]));
    profile.push([0.0, height]);
    revolve(&profile, radial)
}

/// 바닥이 y=0이고 바닥과 벽의 두께가 같은 원통 컵.
pub fn cup(
    radius: f64,
    height: f64,
    thickness: f64,
    radial: u32,
) -> Result<TriangleMesh, GeometryError> {
    positive(radius, "반지름")?;
    positive(height, "높이")?;
    positive(thickness, "두께")?;
    if thickness >= radius || thickness >= height {
        return Err(GeometryError::InvalidDimension("두께"));
    }
    let inner = radius - thickness;
    revolve(
        &[
            [0.0, 0.0],
            [radius, 0.0],
            [radius, height],
            [inner, height],
            [inner, thickness],
            [0.0, thickness],
        ],
        radial,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn assert_close(actual: f64, expected: f64, relative: f64) {
        assert!(
            ((actual - expected) / expected).abs() < relative,
            "{actual} vs {expected}"
        );
    }

    #[test]
    fn cylinder_is_closed_and_matches_analytic_volume() {
        let mesh = cylinder(40.0, 90.0, 128, 8).unwrap();
        assert_eq!(mesh.validate(), Ok(()));
        assert_close(mesh.volume(), PI * 40.0 * 40.0 * 90.0, 0.01);
    }

    #[test]
    fn cup_is_closed_and_matches_analytic_volume() {
        let mesh = cup(40.0, 90.0, 4.0, 128).unwrap();
        assert_eq!(mesh.validate(), Ok(()));
        let expected = PI * (40.0 * 40.0 * 90.0 - 36.0 * 36.0 * 86.0);
        assert_close(mesh.volume(), expected, 0.01);
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(cylinder(0.0, 10.0, 32, 1).is_err());
        assert!(cylinder(f64::NAN, 10.0, 32, 1).is_err());
        assert!(cylinder(10.0, f64::INFINITY, 32, 1).is_err());
        assert!(cylinder(10.0, 10.0, 2, 1).is_err());
        assert!(cylinder(10.0, 10.0, 32, 0).is_err());
        assert!(cup(10.0, 20.0, 10.0, 32).is_err());
        // 축에서 떨어진 단면, 음수 반지름, 뒤집힌 방향
        assert!(revolve(&[[1.0, 0.0], [5.0, 0.0], [0.0, 5.0]], 32).is_err());
        assert!(revolve(&[[0.0, 0.0], [-5.0, 0.0], [0.0, 5.0]], 32).is_err());
        assert!(revolve(&[[0.0, 5.0], [5.0, 5.0], [5.0, 0.0], [0.0, 0.0]], 32).is_err());
    }
}
