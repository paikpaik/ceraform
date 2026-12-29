//! 판 기물을 잘라 붙일 조각으로 펼친다.
//!
//! 벽은 바닥판 위에 세운다. 휘는 벽은 두께 가운데를 기준으로 펼친다.

use crate::plan::{Contour, Corner, ELLIPSE_POINTS, P};
use crate::unfold::{Outline, Piece, Seam};
use crate::{GeometryError, Plan, Tray};
use std::f64::consts::PI;

type V = [f64; 3];

/// 이보다 급하게 휘면 갈라지기 쉽다. 벽 두께의 배수다.
const TIGHT_BEND: f64 = 2.5;

fn minus(a: V, b: V) -> V {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 벽을 휘어 두르는 띠. 아래와 위의 점을 같은 순서로 담는다.
#[derive(Default)]
struct Strip {
    low: Vec<P>,
    high: Vec<P>,
    /// 휘기 시작하거나 끝나는 점의 번호
    bends: Vec<usize>,
}

impl Strip {
    /// 이웃한 두 자리 사이는 평평한 사다리꼴이므로 차례로 눕히면 정확히 펼쳐진다.
    fn new(low: &[V], high: &[V], bends: Vec<usize>) -> Self {
        let slant = |i: usize| dot(minus(high[i], low[i]), minus(high[i], low[i])).sqrt();
        let mut strip = Self {
            low: vec![[0.0, 0.0]],
            high: vec![[0.0, -slant(0)]],
            bends,
        };
        for i in 0..low.len() - 1 {
            let up = minus(high[i], low[i]).map(|v| v / slant(i));
            let (b, t) = (minus(low[i + 1], low[i]), minus(high[i + 1], low[i]));
            // 벽을 따라 위로 간 거리와 그에 직각으로 간 거리
            let part = |v: V| {
                let a = dot(v, up);
                (a, (dot(v, v) - a * a).max(0.0).sqrt())
            };
            let (origin, end) = (strip.low[i], strip.high[i]);
            let u = [0, 1].map(|k| (end[k] - origin[k]) / slant(i));
            let across = [-u[1], u[0]];
            let place = |(a, c): (f64, f64)| [0, 1].map(|k| origin[k] + u[k] * a + across[k] * c);
            let (b, t) = (place(part(b)), place(part(t)));
            strip.low.push(b);
            strip.high.push(t);
        }
        // 양 끝이 수평이 되게 돌린다.
        let end = strip.low[strip.low.len() - 1];
        let (s, c) = (-end[1].atan2(end[0])).sin_cos();
        for p in strip.low.iter_mut().chain(&mut strip.high) {
            *p = [p[0] * c - p[1] * s, p[0] * s + p[1] * c];
        }
        strip
    }

    /// 끝에서 바깥으로 `by`만큼 나간 변. `last`면 오른쪽 끝이다.
    fn edge(&self, last: bool, by: f64) -> [P; 2] {
        let i = if last { self.low.len() - 1 } else { 0 };
        let (low, high) = (self.low[i], self.high[i]);
        let l = (high[0] - low[0]).hypot(high[1] - low[1]);
        let side = if last { by } else { -by };
        let out = [
            -(high[1] - low[1]) / l * side,
            (high[0] - low[0]) / l * side,
        ];
        [low, high].map(|p| [p[0] + out[0], p[1] + out[1]])
    }

    fn same(&self, other: &Self) -> bool {
        self.low.len() == other.low.len()
            && [(&self.low, &other.low), (&self.high, &other.high)]
                .iter()
                .all(|(a, b)| {
                    a.iter()
                        .zip(*b)
                        .all(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.01)
                })
    }

    fn piece(&self, wall: f64, seam: Seam) -> Piece {
        let (before, after, marks): (f64, f64, Vec<[P; 2]>) = match seam {
            Seam::Butt => (0.0, 0.0, Vec::new()),
            Seam::Miter => {
                let marks = [false, true].map(|last| self.edge(last, -wall / 2.0));
                (wall / 2.0, wall / 2.0, marks.to_vec())
            }
            Seam::Overlap(width) => (0.0, width, vec![self.edge(true, 0.0)]),
        };
        let mut outline = self.low.clone();
        let mut top = self.high.clone();
        let last = outline.len() - 1;
        [outline[0], top[0]] = self.edge(false, before);
        [outline[last], top[last]] = self.edge(true, after);
        outline.extend(top.into_iter().rev());
        let bends = self.bends.iter().map(|&i| vec![self.low[i], self.high[i]]);
        let mut notes = Vec::new();
        match seam {
            Seam::Butt => {}
            Seam::Miter => notes.push(
                "양 끝은 점선까지 45도로 자르기(한쪽 끝은 윗면, 반대쪽 끝은 아랫면에서)"
                    .to_string(),
            ),
            Seam::Overlap(_) => notes.push("끝의 점선 바깥은 겹쳐 붙이는 부분".to_string()),
        }
        if !self.bends.is_empty() {
            notes.push("가운데 점선은 휘기 시작하고 끝나는 자리".into());
        }
        Piece {
            guides: marks.iter().map(|m| m.to_vec()).chain(bends).collect(),
            note: join(notes),
            ..Piece::new("벽", 1, Outline::Polygon(outline), wall)
        }
    }
}

fn join(notes: Vec<String>) -> Option<String> {
    (!notes.is_empty()).then(|| notes.join(". "))
}

fn degrees(angle: f64) -> String {
    let text = format!("{:.1}", angle.to_degrees());
    text.trim_end_matches(".0").to_string()
}

impl Tray {
    /// 바닥, 벽, 칸막이를 차례로 돌려준다. `seam`은 휘어 두르는 벽의 이음매다.
    pub fn unfold(&self, seam: Seam) -> Result<Vec<Piece>, GeometryError> {
        self.mesh()?;
        let contour = self.plan.contour()?;
        let dividers = self.divider_pieces(&contour)?;
        let mut pieces = vec![self.base_piece(&contour)?];
        pieces.extend(match contour.sharp() {
            Some(corners) => self.flat_walls(corners),
            None => self.bent_wall(&contour, seam)?,
        });
        pieces.extend(dividers);
        Ok(pieces)
    }

    fn tilt_note(&self, what: &str) -> Option<String> {
        (self.lean_deg.abs() >= 0.5)
            .then(|| format!("{what} {}도 기울여 다듬기", degrees(self.lean().abs())))
    }

    fn base_piece(&self, contour: &Contour) -> Result<Piece, GeometryError> {
        // 기운 벽을 따라 옆면도 기운다. 넓은 쪽 면에 맞춰 자른다.
        let out = self.outer_at(0.0).max(self.outer_at(self.floor));
        let sheet = |ring: Vec<P>| ring.iter().map(|p| [p[0], -p[1]]).collect::<Vec<_>>();
        let outline = match self.plan {
            Plan::Ellipse { width, depth } if width == depth => Outline::Circle {
                diameter: width + 2.0 * out,
            },
            _ => Outline::Polygon(sheet(self.ring(contour, out)?)),
        };
        let mut foot = sheet(self.ring(contour, self.inner_at(self.floor))?);
        foot.push(foot[0]);
        let mut guides = vec![foot];
        let mut notes = vec!["벽 안쪽이 놓일 자리".to_string()];
        if let Some((dividers, layout)) = self.layout()? {
            notes[0] = "벽 안쪽과 칸막이가 놓일 자리".into();
            for [a, b] in self.spans(contour, dividers, &layout, self.floor)? {
                let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                let half = dividers.thickness / 2.0;
                let side = [-(b[1] - a[1]) / l * half, (b[0] - a[0]) / l * half];
                for s in [-1.0, 1.0] {
                    guides.push(sheet(vec![
                        [a[0] + side[0] * s, a[1] + side[1] * s],
                        [b[0] + side[0] * s, b[1] + side[1] * s],
                    ]));
                }
            }
        }
        notes.extend(self.tilt_note("옆면은 벽을 따라"));
        if self.fillet > 0.0 {
            // 직각 구석을 둥글게 메우는 단면과 넓이가 같은 코일
            let coil = 2.0 * self.fillet * ((1.0 - PI / 4.0) / PI).sqrt();
            notes.push(format!(
                "안쪽 구석에는 지름 {coil:.1} mm 코일을 대고 반지름 {:.1} mm로 둥글리기",
                self.fillet
            ));
        }
        Ok(Piece {
            guides,
            note: join(notes),
            ..Piece::new("바닥", 1, outline, self.floor)
        })
    }

    /// 모난 둘레는 변마다 한 장씩 잘라 모서리에서 비스듬히 맞댄다.
    fn flat_walls(&self, corners: &[Corner]) -> Vec<Piece> {
        let (low, high) = (self.floor, self.height);
        let (sin, cos) = self.lean().sin_cos();
        let slant = (high - low) / cos;
        let n = corners.len();
        let mut walls: Vec<(Vec<P>, Piece)> = Vec::new();
        for i in 0..n {
            let ends = [&corners[i], &corners[(i + 1) % n]];
            let normal = ends[0].normals[1];
            let along = [-normal[1], normal[0]];
            // 모서리를 이루는 바깥 면과 안쪽 면의 선. 안쪽 면은 벽에 직각으로 마주 보는 높이에서 잰다.
            let face = |corner: &Corner, inside: bool, y: f64| {
                let d = if inside {
                    self.inner_at(y + self.wall * sin)
                } else {
                    self.outer_at(y)
                };
                let p = corner.moved(d);
                p[0] * along[0] + p[1] * along[1]
            };
            let line = |e: usize, inside: bool| [low, high].map(|y| face(ends[e], inside, y));
            let edges = [0, 1].map(|e| {
                let (outer, inner) = (line(e, false), line(e, true));
                // 볼록한 모서리는 바깥 면이, 오목한 모서리는 안쪽 면이 더 길다.
                if ends[e].turn >= 0.0 {
                    (outer, inner)
                } else {
                    (inner, outer)
                }
            });
            let start = edges[0].0[0].min(edges[0].0[1]);
            let at = |[a, b]: [f64; 2]| [[a - start, slant], [b - start, 0.0]];
            let [left, right] = [at(edges[0].0), at(edges[1].0)];
            let outline = vec![left[0], right[0], right[1], left[1]];
            if let Some((_, piece)) = walls.iter_mut().find(|(old, _)| {
                old.iter()
                    .zip(&outline)
                    .all(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.01)
            }) {
                piece.count += 1;
                continue;
            }
            // 두 벽이 이루는 각의 절반만큼씩 자른다.
            let cuts = ends.map(|c| {
                let bend = (cos * cos * c.turn.cos() + sin * sin)
                    .clamp(-1.0, 1.0)
                    .acos();
                bend / 2.0
            });
            let mut notes = Vec::new();
            let side = |c: &Corner| if c.turn >= 0.0 { "안쪽" } else { "바깥쪽" };
            if degrees(cuts[0]) == degrees(cuts[1]) && side(ends[0]) == side(ends[1]) {
                notes.push(format!(
                    "양 끝 모두 {} 면의 점선까지 {}도로 자르기",
                    side(ends[0]),
                    degrees(cuts[0])
                ));
            } else {
                notes.push(format!(
                    "왼쪽 끝은 {} 면의 점선까지 {}도, 오른쪽 끝은 {} 면의 점선까지 {}도로 자르기",
                    side(ends[0]),
                    degrees(cuts[0]),
                    side(ends[1]),
                    degrees(cuts[1])
                ));
            }
            notes.extend(self.tilt_note("밑변과 윗변은 수평이 되게"));
            let guides = edges.iter().map(|e| at(e.1).to_vec()).collect();
            let shape = Outline::Polygon(outline.clone());
            walls.push((
                outline,
                Piece {
                    guides,
                    note: join(notes),
                    ..Piece::new("벽", 1, shape, self.wall)
                },
            ));
        }
        let many = walls.len() > 1;
        walls
            .into_iter()
            .enumerate()
            .map(|(i, (_, mut piece))| {
                if many {
                    piece.name = format!("벽 {}", i + 1);
                }
                piece
            })
            .collect()
    }

    /// 둥근 둘레는 띠를 휘어 두른다. 기운 벽은 띠가 활처럼 굽으므로 둘로 나눈다.
    fn bent_wall(&self, contour: &Contour, seam: Seam) -> Result<Vec<Piece>, GeometryError> {
        let middle = |y: f64| (self.outer_at(y) + self.inner_at(y)) / 2.0;
        let (low_y, high_y) = (self.floor, self.height);
        let low = self.ring(contour, middle(low_y))?;
        let high = self.ring(contour, middle(high_y))?;
        let n = low.len();
        let length = |ring: &[P], i: usize| {
            let (a, b) = (ring[i % n], ring[(i + 1) % n]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        };
        // 이음매는 곧은 변의 가운데에 둔다. 가장 긴 변 가운데 뒤쪽을 고른다.
        let longest = (0..n).map(|i| length(&high, i)).fold(0.0, f64::max);
        let start = (0..n)
            .filter(|&i| length(&high, i) > longest - 0.01)
            .max_by(|&a, &b| {
                let back = |i: usize| high[i][1] + high[(i + 1) % n][1];
                back(a).total_cmp(&back(b))
            })
            .expect("둘레에는 변이 있다");
        let at = |ring: &[P], i: usize, t: f64, y: f64| {
            let (a, b) = (ring[i % n], ring[(i + 1) % n]);
            [a[0] + (b[0] - a[0]) * t, y, a[1] + (b[1] - a[1]) * t]
        };
        // 휘는 자리는 둥근 모서리의 처음과 끝이다.
        let mut bend = vec![false; n];
        let mut tight = f64::INFINITY;
        if let Contour::Corners(corners) = contour {
            let mut i = 0;
            for corner in corners {
                bend[i] = true;
                i += corner.steps();
                bend[i] = true;
                i += 1;
                let radius =
                    corner.radius + corner.turn.signum() * middle(low_y).min(middle(high_y));
                if corner.steps() > 0 {
                    tight = tight.min(radius);
                }
            }
        } else {
            debug_assert_eq!(n, ELLIPSE_POINTS);
        }
        let halves = if self.lean_deg.abs() < 0.5 { 1 } else { 2 };
        // 둘로 나눌 때는 둘레의 절반인 자리에서 자른다.
        let half = (0..n).map(|i| length(&high, i)).sum::<f64>() / 2.0;
        let mut walked = length(&high, start) / 2.0;
        let mut cut = start + 1;
        while walked + length(&high, cut) < half {
            walked += length(&high, cut);
            cut += 1;
        }
        let split = (cut, (half - walked) / length(&high, cut));
        let ends = match halves {
            1 => vec![((start, 0.5), (start + n, 0.5))],
            _ => vec![((start, 0.5), split), (split, (start + n, 0.5))],
        };
        let strips: Vec<Strip> = ends
            .into_iter()
            .map(|((i, t), (j, u))| {
                let inner: Vec<usize> = (i + 1..=j).collect();
                let line = |ring: &[P], y: f64| {
                    let mut line = vec![at(ring, i, t, y)];
                    line.extend(inner.iter().map(|&k| at(ring, k, 0.0, y)));
                    line.push(at(ring, j, u, y));
                    line
                };
                let bends = inner.iter().enumerate().filter(|(_, &k)| bend[k % n]);
                Strip::new(
                    &line(&low, low_y),
                    &line(&high, high_y),
                    bends.map(|(at, _)| at + 1).collect(),
                )
            })
            .collect();
        let same = strips.len() == 2 && strips[0].same(&strips[1]);
        let finish = |mut piece: Piece, name: &str, count: u32| {
            piece.name = name.into();
            piece.count = count;
            let mut notes: Vec<String> = piece.note.take().into_iter().collect();
            notes.extend(self.tilt_note("밑변과 윗변은 수평이 되게"));
            if tight < TIGHT_BEND * self.wall {
                notes.push("급하게 휘는 자리는 안쪽에 얕은 칼집을 내고 흙물을 발라 휘기".into());
            }
            piece.note = join(notes);
            piece
        };
        Ok(match (&strips[..], same) {
            ([one], _) => vec![finish(one.piece(self.wall, seam), "벽", 1)],
            ([one, _], true) => vec![finish(one.piece(self.wall, seam), "벽", 2)],
            (all, _) => all
                .iter()
                .enumerate()
                .map(|(i, s)| finish(s.piece(self.wall, seam), &format!("벽 {}", i + 1), 1))
                .collect(),
        })
    }

    /// 바닥 위에 세우는 칸막이. 기운 벽에 닿는 끝은 비스듬하다.
    fn divider_pieces(&self, contour: &Contour) -> Result<Vec<Piece>, GeometryError> {
        let Some((dividers, layout)) = self.layout()? else {
            return Ok(Vec::new());
        };
        let low = self.spans(contour, dividers, &layout, self.floor)?;
        let high = self.spans(contour, dividers, &layout, dividers.height)?;
        let tall = dividers.height - self.floor;
        let many = low.len() > 1;
        Ok(low
            .iter()
            .zip(&high)
            .enumerate()
            .map(|(i, (low, high))| {
                let l = (low[1][0] - low[0][0]).hypot(low[1][1] - low[0][1]);
                let along = [0, 1].map(|k| (low[1][k] - low[0][k]) / l);
                let s = |p: P| (p[0] - low[0][0]) * along[0] + (p[1] - low[0][1]) * along[1];
                let [a, b] = high.map(s);
                let left = a.min(0.0);
                let outline = vec![
                    [-left, tall],
                    [l - left, tall],
                    [b - left, 0.0],
                    [a - left, 0.0],
                ];
                let name = if many {
                    format!("칸막이 {}", i + 1)
                } else {
                    "칸막이".into()
                };
                Piece::new(&name, 1, Outline::Polygon(outline), dividers.thickness)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polygon::signed_area;
    use crate::{unfold_cup, unfold_open_box, Cut, Dividers};

    fn tray(plan: Plan, lean_deg: f64) -> Tray {
        Tray {
            plan,
            height: 60.0,
            lean_deg,
            wall: 5.0,
            floor: 5.0,
            lip: 0.0,
            fillet: 0.0,
            edge: 0.0,
            dividers: None,
        }
    }

    fn rectangle(corner: f64) -> Plan {
        Plan::Rectangle {
            width: 200.0,
            depth: 140.0,
            corner,
        }
    }

    fn clay(pieces: &[Piece]) -> f64 {
        let area = |p: &Piece| match &p.outline {
            Outline::Circle { diameter } => PI * diameter * diameter / 4.0,
            Outline::Polygon(points) => signed_area(points).abs(),
        };
        pieces
            .iter()
            .map(|p| area(p) * p.thickness * p.count as f64)
            .sum()
    }

    #[test]
    fn hexagon_walls_are_cut_at_thirty_degrees() {
        let hexagon = Plan::Polygon {
            sides: 6,
            diameter: 100.0,
            corner: 0.0,
        };
        let pieces = tray(hexagon, 0.0).unfold(Seam::Butt).unwrap();
        let wall = &pieces[1];
        assert_eq!((pieces.len(), wall.count), (2, 6));
        assert!(wall.note.as_ref().unwrap().contains("30도"));
        let [length, height] = wall.outline.bounds().1;
        assert!((length - 100.0 / 3f64.sqrt()).abs() < 1e-9);
        assert!((height - 55.0).abs() < 1e-9);
        // 안쪽 면의 점선은 두께 × tan 30°만큼 들어간다.
        assert!((wall.guides[0][0][0] - 5.0 / 3f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn upright_walls_agree_with_the_box_and_the_cup() {
        let boxed = unfold_open_box(200.0, 140.0, 60.0, 5.0, Seam::Miter);
        let ours = tray(rectangle(0.0), 0.0).unfold(Seam::Miter).unwrap();
        let sizes = |pieces: &[Piece]| {
            let mut all: Vec<_> = pieces
                .iter()
                .map(|p| (p.outline.bounds().1, p.count))
                .collect();
            all.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
            all
        };
        for (a, b) in sizes(&boxed).iter().zip(sizes(&ours)) {
            assert!((a.0[0] - b.0[0]).abs() < 1e-9 && (a.0[1] - b.0[1]).abs() < 1e-9);
            assert_eq!(a.1, b.1);
        }
        let round = Plan::Ellipse {
            width: 80.0,
            depth: 80.0,
        };
        for seam in [Seam::Butt, Seam::Miter, Seam::Overlap(12.0)] {
            let cup = &unfold_cup(80.0, 60.0, 5.0, seam)[0];
            let band = &tray(round.clone(), 0.0).unfold(seam).unwrap()[1];
            let (a, b) = (cup.outline.bounds().1, band.outline.bounds().1);
            assert!(
                (a[0] - b[0]).abs() < 0.1 && (a[1] - b[1]).abs() < 1e-9,
                "{a:?} {b:?}"
            );
            assert_eq!(cup.guides.len(), band.guides.len());
        }
    }

    #[test]
    fn pieces_use_the_same_clay_as_the_solid() {
        for (corner, lean) in [(30.0, 0.0), (30.0, 12.0), (30.0, -12.0)] {
            let tray = tray(rectangle(corner), lean);
            let solid = tray.mesh().unwrap().volume();
            let cut = clay(&tray.unfold(Seam::Butt).unwrap());
            assert!(
                (cut / solid - 1.0).abs() < 0.01,
                "{corner} {lean}: {cut} {solid}"
            );
        }
    }

    #[test]
    fn leaning_band_bows_and_comes_in_equal_halves() {
        let pieces = tray(rectangle(30.0), 12.0).unfold(Seam::Butt).unwrap();
        assert_eq!((pieces.len(), pieces[1].count), (2, 2));
        let Outline::Polygon(points) = &pieces[1].outline else {
            panic!()
        };
        // 위가 더 넓은 벽은 가운데가 위로 솟은 띠다.
        let n = points.len() / 2;
        assert!(
            points[0][1].abs() < 1e-9 && points[n / 2][1] < -5.0,
            "{points:?}"
        );
    }

    #[test]
    fn dividers_lean_with_the_wall() {
        let mut tray = tray(rectangle(30.0), 12.0);
        tray.dividers = Some(Dividers {
            height: 40.0,
            thickness: 6.0,
            corner: 10.0,
            cuts: vec![
                Cut {
                    cell: 0,
                    angle_deg: 0.0,
                    at: 0.0,
                },
                Cut {
                    cell: 0,
                    angle_deg: 90.0,
                    at: 0.0,
                },
            ],
        });
        let pieces = tray.unfold(Seam::Miter).unwrap();
        let names: Vec<_> = pieces.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["바닥", "벽", "칸막이 1", "칸막이 2"]);
        let Outline::Polygon(long) = &pieces[2].outline else {
            panic!()
        };
        let spread = 2.0 * 35.0 * 12f64.to_radians().tan();
        assert!(((long[2][0] - long[3][0]) - (long[1][0] - long[0][0]) - spread).abs() < 1e-6);
        let [length, height] = pieces[3].outline.bounds().1;
        assert!(length < 70.0 && (height - 35.0).abs() < 1e-9);
        // 바닥판에는 벽 자리 하나와 칸막이마다 두 줄
        assert_eq!(pieces[0].guides.len(), 5);
    }
}
