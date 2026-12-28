//! 단순 다각형 검사와 삼각 분할.

use crate::GeometryError;

type P = [f64; 2];

/// a→b→c가 반시계 방향이면 양수.
fn turn(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

pub(crate) fn signed_area(points: &[P]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

fn on_segment(a: P, b: P, p: P) -> bool {
    turn(a, b, p) == 0.0
        && (a[0].min(b[0])..=a[0].max(b[0])).contains(&p[0])
        && (a[1].min(b[1])..=a[1].max(b[1])).contains(&p[1])
}

/// 두 선분이 만나거나 닿으면 참.
fn touches(a: P, b: P, c: P, d: P) -> bool {
    let (d1, d2) = (turn(a, b, c), turn(a, b, d));
    let (d3, d4) = (turn(c, d, a), turn(c, d, b));
    let opposite = |x: f64, y: f64| (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0);
    (opposite(d1, d2) && opposite(d3, d4))
        || on_segment(a, b, c)
        || on_segment(a, b, d)
        || on_segment(c, d, a)
        || on_segment(c, d, b)
}

/// 변이 서로 만나지 않는 다각형인지 검사한다.
pub(crate) fn is_simple(points: &[P]) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        if a == b {
            return false;
        }
        // 이웃한 변이 되접히는 경우
        let c = points[(i + 2) % n];
        let forward = (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1]);
        if turn(a, b, c) == 0.0 && forward <= 0.0 {
            return false;
        }
        for j in i + 2..n {
            if (j + 1) % n != i && touches(a, b, points[j], points[(j + 1) % n]) {
                return false;
            }
        }
    }
    true
}

/// 반시계 방향 단순 다각형을 귀 자르기로 나눈다.
///
/// 일직선 위의 점도 빠뜨리지 않으므로 옆면과 틈 없이 이어진다.
pub(crate) fn triangulate(points: &[P]) -> Result<Vec<[u32; 3]>, GeometryError> {
    let mut rest: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len().saturating_sub(2));
    while rest.len() > 3 {
        let n = rest.len();
        let corners = |i: usize| [rest[(i + n - 1) % n], rest[i], rest[(i + 1) % n]];
        let ear = (0..n)
            .find(|&i| {
                let t = corners(i);
                let [a, b, c] = t.map(|v| points[v]);
                turn(a, b, c) > 0.0
                    && rest.iter().filter(|v| !t.contains(v)).all(|&v| {
                        let p = points[v];
                        turn(a, b, p) < 0.0 || turn(b, c, p) < 0.0 || turn(c, a, p) < 0.0
                    })
            })
            .ok_or(GeometryError::InvalidProfile("윤곽을 채울 수 없습니다"))?;
        triangles.push(corners(ear).map(|v| v as u32));
        rest.remove(ear);
    }
    if turn(points[rest[0]], points[rest[1]], points[rest[2]]) <= 0.0 {
        return Err(GeometryError::InvalidProfile("윤곽을 채울 수 없습니다"));
    }
    triangles.push([rest[0] as u32, rest[1] as u32, rest[2] as u32]);
    Ok(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_polygon_check() {
        assert!(is_simple(&[[0., 0.], [4., 0.], [4., 4.], [0., 4.]]));
        assert!(!is_simple(&[[0., 0.], [4., 4.], [4., 0.], [0., 4.]]));
        assert!(!is_simple(&[[0., 0.], [4., 0.], [2., 0.]]));
        // 꼭짓점이 다른 변에 닿기만 해도 거부
        assert!(!is_simple(&[
            [0., 0.],
            [4., 0.],
            [4., 4.],
            [2., 0.],
            [0., 4.]
        ]));
    }

    #[test]
    fn triangulation_preserves_area_and_vertices() {
        let shapes: [&[P]; 3] = [
            // 일직선 위의 점 포함
            &[[0., 0.], [2., 0.], [4., 0.], [4., 4.], [2., 4.], [0., 4.]],
            // 오목한 L자
            &[[0., 0.], [6., 0.], [6., 2.], [2., 2.], [2., 6.], [0., 6.]],
            // 별 모양
            &[
                [0., 5.],
                [-1.2, 1.6],
                [-4.8, 1.5],
                [-1.9, -0.6],
                [-2.9, -4.],
                [0., -2.],
                [2.9, -4.],
                [1.9, -0.6],
                [4.8, 1.5],
                [1.2, 1.6],
            ],
        ];
        for shape in shapes {
            let triangles = triangulate(shape).unwrap();
            assert_eq!(triangles.len(), shape.len() - 2);
            let area: f64 = triangles
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| shape[i as usize]);
                    turn(a, b, c) / 2.0
                })
                .sum();
            assert!((area - signed_area(shape)).abs() < 1e-9);
        }
    }
}
