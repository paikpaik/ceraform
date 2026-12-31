//! 실제 크기로 출력하는 도면. 좌표는 mm이고 y가 아래로 증가한다.

use crate::unfold::{Outline, Piece};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// 따라 자르는 선
    Cut,
    /// 형상의 외곽선
    Edge,
    /// 자르지 않고 표시만 하는 점선
    Guide,
    /// 치수선과 빗금
    Thin,
    /// 회전축
    Axis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Path {
        points: Vec<[f64; 2]>,
        closed: bool,
        line: Line,
    },
    Circle {
        center: [f64; 2],
        radius: f64,
        line: Line,
    },
    /// `at`은 글자 밑줄의 높이다.
    Text {
        at: [f64; 2],
        text: String,
        align: Align,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawing {
    pub marks: Vec<Mark>,
    /// 도면 아래에 적는 설명
    pub captions: Vec<String>,
}

impl Drawing {
    pub const TEXT_MM: f64 = 3.0;

    pub fn path(&mut self, line: Line, points: impl Into<Vec<[f64; 2]>>) {
        self.marks.push(Mark::Path {
            points: points.into(),
            closed: false,
            line,
        });
    }

    pub fn polygon(&mut self, line: Line, points: impl Into<Vec<[f64; 2]>>) {
        self.marks.push(Mark::Path {
            points: points.into(),
            closed: true,
            line,
        });
    }

    pub fn text(&mut self, at: [f64; 2], align: Align, text: impl Into<String>) {
        self.marks.push(Mark::Text {
            at,
            text: text.into(),
            align,
        });
    }

    /// 두 점 사이의 치수. 양 끝에 짧은 빗금을 긋는다. 세로 치수의 글자는 `align` 쪽에 놓는다.
    pub fn dimension(&mut self, a: [f64; 2], b: [f64; 2], align: Align, text: impl Into<String>) {
        self.path(Line::Thin, [a, b]);
        for [x, y] in [a, b] {
            self.path(Line::Thin, [[x - 0.8, y + 0.8], [x + 0.8, y - 0.8]]);
        }
        let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let at = match align {
            Align::Middle => [middle[0], middle[1] - 1.0],
            Align::Start => [middle[0] + 1.5, middle[1] + 1.0],
            Align::End => [middle[0] - 1.5, middle[1] + 1.0],
        };
        self.text(at, align, text);
    }

    /// 글자 폭의 어림값. 글꼴마다 조금씩 다르다.
    pub fn text_width(text: &str) -> f64 {
        let em: f64 = text
            .chars()
            .map(|c| if c >= '\u{1100}' { 0.9 } else { 0.55 })
            .sum();
        em * Self::TEXT_MM
    }

    /// 왼쪽 위 모서리와 크기: `([x, y], [너비, 높이])`
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        let mut cover = |p: [f64; 2]| {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        };
        for mark in &self.marks {
            match mark {
                Mark::Path { points, .. } => points.iter().for_each(|&p| cover(p)),
                Mark::Circle { center, radius, .. } => {
                    cover(center.map(|v| v - radius));
                    cover(center.map(|v| v + radius));
                }
                Mark::Text { at, text, align } => {
                    let width = Self::text_width(text);
                    let x = align.start(at[0], width);
                    cover([x, at[1] - Self::TEXT_MM]);
                    cover([x + width, at[1] + 0.3 * Self::TEXT_MM]);
                }
            }
        }
        (lo, [hi[0] - lo[0], hi[1] - lo[1]])
    }
}

impl Align {
    /// 폭이 `width`인 글자가 시작하는 x
    pub fn start(self, x: f64, width: f64) -> f64 {
        match self {
            Self::Start => x,
            Self::Middle => x - width / 2.0,
            Self::End => x - width,
        }
    }
}

impl From<&Piece> for Drawing {
    fn from(piece: &Piece) -> Self {
        let mut drawing = Self::default();
        for guide in &piece.guides {
            drawing.path(Line::Guide, guide.clone());
        }
        match &piece.outline {
            Outline::Polygon(points) => drawing.polygon(Line::Cut, points.clone()),
            Outline::Circle { diameter } => {
                drawing.marks.push(Mark::Circle {
                    center: [0.0; 2],
                    radius: diameter / 2.0,
                    line: Line::Cut,
                });
                drawing.path(Line::Thin, [[-4.0, 0.0], [4.0, 0.0]]);
                drawing.path(Line::Thin, [[0.0, -4.0], [0.0, 4.0]]);
            }
        }
        drawing
    }
}

/// 다각형 안을 채우는 45도 빗금
pub fn hatch(polygon: &[[f64; 2]], spacing: f64) -> Vec<[[f64; 2]; 2]> {
    hatch_all(&[polygon], spacing)
}

/// 여러 다각형을 함께 채운다. 다각형 안에 든 다각형은 빈 곳이다.
pub fn hatch_all(polygons: &[&[[f64; 2]]], spacing: f64) -> Vec<[[f64; 2]; 2]> {
    let key = |p: [f64; 2]| p[0] + p[1];
    let keys = || polygons.iter().copied().flatten().map(|&p| key(p));
    let lo = keys().fold(f64::INFINITY, f64::min);
    let hi = keys().fold(f64::NEG_INFINITY, f64::max);
    let step = spacing * std::f64::consts::SQRT_2;
    let mut lines = Vec::new();
    // 꼭짓점을 정확히 지나지 않게 반 칸 어긋나게 시작한다.
    let mut level = lo + step * 0.5;
    while level < hi {
        let sides = polygons
            .iter()
            .flat_map(|polygon| (0..polygon.len()).map(move |i| (*polygon, i)));
        let mut hits: Vec<[f64; 2]> = sides
            .filter_map(|(polygon, i)| {
                let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
                let (ka, kb) = (key(a), key(b));
                ((ka <= level) != (kb <= level)).then(|| {
                    let t = (level - ka) / (kb - ka);
                    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
                })
            })
            .collect();
        hits.sort_by(|a, b| a[0].total_cmp(&b[0]));
        lines.extend(hits.as_chunks::<2>().0);
        level += step;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatching_stays_inside_the_shape() {
        // ㄷ자 모양의 파인 곳은 채우지 않는다.
        let c = [
            [0.0, 0.0],
            [30.0, 0.0],
            [30.0, 10.0],
            [10.0, 10.0],
            [10.0, 20.0],
            [30.0, 20.0],
            [30.0, 30.0],
            [0.0, 30.0],
        ];
        let lines = hatch(&c, 2.0);
        assert!(lines.len() > 15);
        for [a, b] in lines {
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            assert!(!(middle[0] > 10.0 && middle[1] > 10.0 && middle[1] < 20.0));
        }
    }
}
