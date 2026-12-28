use crate::loft::{fan, loft};
use crate::polygon::{is_simple, signed_area, triangulate};
use crate::{positive, GeometryError, TriangleMesh};

/// `[x, z]` 윤곽을 y=0에서 위로 `thickness`만큼 돌출한다. 윤곽 방향은 상관없다.
pub fn extrude(outline: &[[f64; 2]], thickness: f64) -> Result<TriangleMesh, GeometryError> {
    positive(thickness, "두께")?;
    if outline.len() < 3 {
        return Err(GeometryError::InvalidProfile(
            "윤곽 점이 3개 이상 필요합니다",
        ));
    }
    if outline.iter().flatten().any(|v| !v.is_finite()) {
        return Err(GeometryError::InvalidProfile("유한하지 않은 좌표"));
    }
    // 위(+Y)에서 볼 때 반시계가 되도록 (z, x) 평면에서 다룬다.
    let mut ring: Vec<[f64; 2]> = outline.iter().map(|&[x, z]| [z, x]).collect();
    if !is_simple(&ring) {
        return Err(GeometryError::InvalidProfile(
            "윤곽선이 서로 겹치거나 닿습니다",
        ));
    }
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let cap = triangulate(&ring)?;
    let at = |y: f64| ring.iter().map(|&[z, x]| [x, y, z]).collect();
    Ok(loft(&[at(0.0), at(thickness)], &cap))
}

fn rectangle(width: f64, depth: f64, y: f64) -> Vec<[f64; 3]> {
    let (x, z) = (width / 2.0, depth / 2.0);
    vec![[-x, y, -z], [-x, y, z], [x, y, z], [x, y, -z]]
}

/// 바닥 중심이 원점인 속이 찬 직육면체.
pub fn block(width: f64, depth: f64, height: f64) -> Result<TriangleMesh, GeometryError> {
    positive(width, "너비")?;
    positive(depth, "깊이")?;
    positive(height, "높이")?;
    Ok(loft(
        &[
            rectangle(width, depth, 0.0),
            rectangle(width, depth, height),
        ],
        &fan(4),
    ))
}

/// 바닥과 벽의 두께가 같고 위가 열린 상자.
pub fn open_box(
    width: f64,
    depth: f64,
    height: f64,
    wall: f64,
) -> Result<TriangleMesh, GeometryError> {
    positive(width, "너비")?;
    positive(depth, "깊이")?;
    positive(height, "높이")?;
    positive(wall, "두께")?;
    if 2.0 * wall >= width.min(depth) || wall >= height {
        return Err(GeometryError::InvalidDimension("두께"));
    }
    let (w, d) = (width - 2.0 * wall, depth - 2.0 * wall);
    Ok(loft(
        &[
            rectangle(width, depth, 0.0),
            rectangle(width, depth, height),
            rectangle(w, d, height),
            rectangle(w, d, wall),
        ],
        &fan(4),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_are_closed_with_exact_volume() {
        let solid = block(80.0, 60.0, 40.0).unwrap();
        assert_eq!(solid.validate(), Ok(()));
        assert!((solid.volume() - 192_000.0).abs() < 1e-6);

        let open = open_box(80.0, 60.0, 40.0, 5.0).unwrap();
        assert_eq!(open.validate(), Ok(()));
        assert!((open.volume() - (192_000.0 - 70.0 * 50.0 * 35.0)).abs() < 1e-6);
    }

    #[test]
    fn extrusion_is_independent_of_outline_direction() {
        let mut outline = vec![
            [0., 0.],
            [60., 0.],
            [60., 20.],
            [20., 20.],
            [20., 60.],
            [0., 60.],
        ];
        for _ in 0..2 {
            let mesh = extrude(&outline, 6.0).unwrap();
            assert_eq!(mesh.validate(), Ok(()));
            assert!((mesh.volume() - 2000.0 * 6.0).abs() < 1e-6);
            outline.reverse();
        }
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(extrude(&[[0., 0.], [4., 4.], [4., 0.], [0., 4.]], 5.0).is_err());
        assert!(extrude(&[[0., 0.], [4., 0.], [4., f64::NAN]], 5.0).is_err());
        assert!(extrude(&[[0., 0.], [4., 0.], [4., 4.]], 0.0).is_err());
        assert!(open_box(20.0, 80.0, 40.0, 10.0).is_err());
        assert!(block(-1.0, 1.0, 1.0).is_err());
    }
}
