//! 판으로 만드는 기물을 재단할 조각으로 펼친다.
//!
//! 벽은 바닥판 위에 세운다. 이음매 여유를 빼면 조각의 부피 합은 원래 형상과 같다.

use std::f64::consts::PI;

/// 조각을 위에서 본 외곽선(mm).
#[derive(Debug, Clone, PartialEq)]
pub enum Outline {
    /// y가 아래로 증가하는 좌표의 다각형.
    Polygon(Vec<[f64; 2]>),
    Circle {
        diameter: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub name: String,
    pub count: u32,
    pub outline: Outline,
    pub thickness: f64,
    /// 자르거나 겹치거나 붙이는 자리의 선. `outline`과 같은 좌표다.
    pub guides: Vec<Vec<[f64; 2]>>,
    pub note: Option<String>,
}

impl Outline {
    fn rectangle(width: f64, height: f64) -> Self {
        Self::Polygon(vec![
            [0.0, 0.0],
            [width, 0.0],
            [width, height],
            [0.0, height],
        ])
    }

    /// 왼쪽 위 모서리와 크기: `([x, y], [너비, 높이])`
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        match self {
            Self::Circle { diameter } => ([-diameter / 2.0; 2], [*diameter; 2]),
            Self::Polygon(points) => {
                let edge = |k: usize, pick: fn(f64, f64) -> f64, start: f64| {
                    points.iter().map(|p| p[k]).fold(start, pick)
                };
                let lo = [0, 1].map(|k| edge(k, f64::min, f64::INFINITY));
                let hi = [0, 1].map(|k| edge(k, f64::max, f64::NEG_INFINITY));
                (lo, [hi[0] - lo[0], hi[1] - lo[1]])
            }
        }
    }
}

impl Piece {
    pub fn new(name: &str, count: u32, outline: Outline, thickness: f64) -> Self {
        Self {
            name: name.into(),
            count,
            outline,
            thickness,
            guides: Vec::new(),
            note: None,
        }
    }
}

/// 세로 이음매를 붙이는 방법.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seam {
    /// 직각으로 자른 단면끼리 맞댄다.
    Butt,
    /// 양 끝을 45도로 비스듬히 잘라 맞댄다. 붙는 면이 넓고 두께가 일정하다.
    Miter,
    /// 한쪽 끝을 이 폭만큼 겹친다. 원통에만 쓴다.
    Overlap(f64),
}

const MITER_NOTE: &str = "양 끝 모두 안쪽 면의 점선까지 45도로 자르기";

/// 양 끝에서 `inset`만큼 안쪽에 세로 안내선을 그은 직사각형 벽.
fn wall_with_guides(
    name: &str,
    count: u32,
    [length, height]: [f64; 2],
    thickness: f64,
    insets: &[f64],
    note: &str,
) -> Piece {
    Piece {
        guides: insets
            .iter()
            .map(|&x| vec![[x, 0.0], [x, height]])
            .collect(),
        note: Some(note.into()),
        ..Piece::new(name, count, Outline::rectangle(length, height), thickness)
    }
}

/// 원통 컵. 벽 길이는 판 두께의 가운데를 기준으로 잰 둘레에 이음매 여유를 더한다.
pub fn unfold_cup(diameter: f64, height: f64, wall: f64, seam: Seam) -> Vec<Piece> {
    let around = PI * (diameter - wall);
    let side = height - wall;
    let body = match seam {
        Seam::Butt => Piece::new("벽", 1, Outline::rectangle(around, side), wall),
        // 두 끝을 나란히 기울여 자르므로 윗면과 아랫면이 두께만큼 어긋난다.
        Seam::Miter => wall_with_guides(
            "벽",
            1,
            [around + wall, side],
            wall,
            &[wall, around],
            "점선까지 45도로 자르기: 한쪽 끝은 윗면, 반대쪽 끝은 아랫면에서",
        ),
        Seam::Overlap(width) => wall_with_guides(
            "벽",
            1,
            [around + width, side],
            wall,
            &[around],
            "점선 바깥은 겹쳐 붙이는 부분",
        ),
    };
    vec![
        body,
        Piece::new("바닥", 1, Outline::Circle { diameter }, wall),
    ]
}

/// 열린 상자. 맞댈 때는 좌우 벽을 앞뒤 벽 사이에 끼우고, 사선이면 네 모서리를 45도로 맞춘다.
pub fn unfold_open_box(width: f64, depth: f64, height: f64, wall: f64, seam: Seam) -> Vec<Piece> {
    let side = height - wall;
    let mut pieces = vec![Piece::new(
        "바닥",
        1,
        Outline::rectangle(width, depth),
        wall,
    )];
    pieces.extend(match seam {
        Seam::Miter => [("앞뒤 벽", width), ("좌우 벽", depth)].map(|(name, length)| {
            wall_with_guides(
                name,
                2,
                [length, side],
                wall,
                &[wall, length - wall],
                MITER_NOTE,
            )
        }),
        Seam::Butt | Seam::Overlap(_) => [("앞뒤 벽", width), ("좌우 벽", depth - 2.0 * wall)]
            .map(|(name, length)| Piece::new(name, 2, Outline::rectangle(length, side), wall)),
    });
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cup, open_box};

    fn clay_volume(pieces: &[Piece]) -> f64 {
        pieces
            .iter()
            .map(|p| {
                let area = match &p.outline {
                    Outline::Circle { diameter } => PI * diameter * diameter / 4.0,
                    Outline::Polygon(points) => crate::polygon::signed_area(points).abs(),
                };
                area * p.thickness * p.count as f64
            })
            .sum()
    }

    #[test]
    fn butt_pieces_use_the_same_clay_as_the_solid() {
        let mesh = cup(40.0, 90.0, 4.0, 2048).unwrap();
        let pieces = unfold_cup(80.0, 90.0, 4.0, Seam::Butt);
        assert!((clay_volume(&pieces) / mesh.volume() - 1.0).abs() < 1e-5);

        let mesh = open_box(90.0, 70.0, 60.0, 5.0).unwrap();
        let pieces = unfold_open_box(90.0, 70.0, 60.0, 5.0, Seam::Butt);
        assert!((clay_volume(&pieces) - mesh.volume()).abs() < 1e-6);
    }

    #[test]
    fn mitered_pieces_match_the_solid_after_trimming() {
        // 45도로 자르면 끝마다 두께² / 2 × 높이만큼 떨어져 나간다.
        let trimmed = |ends: f64, wall: f64, side: f64| ends * wall * wall / 2.0 * side;

        let mesh = cup(40.0, 90.0, 4.0, 2048).unwrap();
        let pieces = unfold_cup(80.0, 90.0, 4.0, Seam::Miter);
        let volume = clay_volume(&pieces) - trimmed(2.0, 4.0, 86.0);
        assert!((volume / mesh.volume() - 1.0).abs() < 1e-5);

        let mesh = open_box(90.0, 70.0, 60.0, 5.0).unwrap();
        let pieces = unfold_open_box(90.0, 70.0, 60.0, 5.0, Seam::Miter);
        let volume = clay_volume(&pieces) - trimmed(8.0, 5.0, 55.0);
        assert!((volume - mesh.volume()).abs() < 1e-6);
    }

    #[test]
    fn cup_wall_length_includes_the_seam() {
        let around = 238.761;
        for (seam, extra, guides) in [
            (Seam::Butt, 0.0, 0),
            (Seam::Miter, 4.0, 2),
            (Seam::Overlap(12.0), 12.0, 1),
        ] {
            let wall = &unfold_cup(80.0, 90.0, 4.0, seam)[0];
            let (_, [length, height]) = wall.outline.bounds();
            assert!((length - around - extra).abs() < 1e-3);
            assert!((height - 86.0).abs() < 1e-9);
            assert_eq!(wall.guides.len(), guides);
        }
    }
}
