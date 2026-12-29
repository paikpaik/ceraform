//! 판을 잘라 세운 기물. 다각형, 둥근 사각형, 타원이나 직접 그린 바닥에 벽을 두르고 칸막이로 나눈다.
//!
//! 옆에서 본 단면은 `[입구 둘레에서 바깥으로 나간 거리, 높이]`로 다룬다.

use crate::loft::loft_between;
use crate::plan::{unformable, Contour, MIN_RADIUS_MM, P};
use crate::polygon::triangulate;
use crate::{boolean, positive, tidy, BooleanOp, GeometryError, Plan, TriangleMesh};
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Debug, Clone, PartialEq)]
pub struct Tray {
    /// 입구 바깥 둘레
    pub plan: Plan,
    pub height: f64,
    /// 벽이 위로 갈수록 바깥으로 벌어지는 각도. 음수면 오므라든다.
    pub lean_deg: f64,
    /// 벽의 두께. 벽에 직각으로 잰다.
    pub wall: f64,
    pub floor: f64,
    /// 입구를 둥글리는 반지름
    pub lip: f64,
    /// 안쪽 바닥과 벽 사이를 둥글리는 반지름
    pub fillet: f64,
    /// 바깥 밑 모서리를 둥글리는 반지름
    pub edge: f64,
    pub dividers: Option<Dividers>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dividers {
    /// 바닥 밑에서 칸막이 윗면까지
    pub height: f64,
    pub thickness: f64,
    /// 위에서 볼 때 칸의 구석을 둥글리는 반지름
    pub corner: f64,
    pub cuts: Vec<Cut>,
}

/// 칸 하나를 둘로 나누는 칸막이.
///
/// 뒤쪽(또는 왼쪽)에 남는 칸이 원래 번호를 지키고 앞쪽(또는 오른쪽) 칸이 새 번호를 받는다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub cell: usize,
    /// 0이면 좌우로, 90이면 앞뒤로 뻗는다. 위에서 볼 때 반시계로 돈다.
    pub angle_deg: f64,
    /// 가운데에서 칸막이까지의 거리. 앞쪽이나 오른쪽이 양수다.
    pub at: f64,
}

/// 칸막이로 나뉜 칸.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// 위에서 본 `[x, z]` 둘레. 칸막이 윗면의 둥근 부분은 칸막이로 본다.
    pub outline: Vec<[f64; 2]>,
    /// 칸막이 높이까지 담기는 부피
    pub volume: f64,
}

/// 위에서 본 배치. 좌표는 `[x, z]`다.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayPlan {
    pub rim: Vec<[f64; 2]>,
    /// 칸막이가 없으면 비어 있다.
    pub cells: Vec<Cell>,
    /// 칸막이마다 가운데 선의 두 끝
    pub cuts: Vec<[[f64; 2]; 2]>,
}

/// 칸막이가 놓인 직선. `normal`이 가리키는 쪽이 새 칸이다.
struct Line {
    normal: P,
    at: f64,
}

/// 칸을 둘러싼 칸막이의 번호와, 그 앞(+1)인지 뒤(-1)인지.
type Walls = Vec<(usize, f64)>;

pub(crate) struct Layout {
    lines: Vec<Line>,
    /// 칸막이를 세우기 직전에 그 칸을 둘러싸던 것들
    parents: Vec<Walls>,
    cells: Vec<Walls>,
}

/// 칸의 한 층. 구석의 둥근 부분과 그사이의 벽을 번갈아 담는다.
struct Loop {
    /// 구석을 지난 뒤 따라가는 칸막이. 벽이면 `None`.
    sides: Vec<Option<usize>>,
    arcs: Vec<Vec<P>>,
    /// 벽을 따라가는 구간의 `(둘레에서의 위치, 점)`. 첫 점과 끝 점은 둥근 부분과 같다.
    runs: Vec<Vec<(f64, P)>>,
    /// 벽을 이루는 점의 개수
    around: f64,
}

const FILLET_STEPS: usize = 9;
const ROUND_STEPS: usize = 8;
const CORNER_STEPS: usize = 10;
/// 칸막이 위로 벽이 남아야 하는 높이.
const CLEAR_MM: f64 = 0.5;

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn lerp(a: P, b: P, t: f64) -> P {
    [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn lift(ring: &[P], y: f64) -> Vec<[f64; 3]> {
    ring.iter().map(|p| [p[0], y, -p[1]]).collect()
}

fn flat(ring: &[P]) -> Vec<[f64; 2]> {
    ring.iter().map(|p| [p[0], -p[1]]).collect()
}

/// 꺾인 자리 `b`를 반지름 `r`로 둥글린 점들. 두께 방향으로 자리가 없으면 `None`.
fn rounded(a: P, b: P, c: P, r: f64, room: [f64; 2]) -> Option<Vec<P>> {
    if r == 0.0 {
        return Some(vec![b]);
    }
    let unit = |v: P| {
        let l = dot(v, v).sqrt();
        [v[0] / l, v[1] / l]
    };
    let (u, v) = (unit(sub(a, b)), unit(sub(c, b)));
    let half = dot(u, v).clamp(-1.0, 1.0).acos() / 2.0;
    let reach = r / half.tan();
    if reach > room[0].min(room[1]) + 1e-9 {
        return None;
    }
    let middle = unit([u[0] + v[0], u[1] + v[1]]);
    let center = [0, 1].map(|k| b[k] + middle[k] * r / half.sin());
    let from = sub([0, 1].map(|k| b[k] + u[k] * reach), center);
    let sweep = std::f64::consts::PI - 2.0 * half;
    let side = (u[0] * v[1] - u[1] * v[0]).signum();
    Some(
        (0..=ROUND_STEPS)
            .map(|i| {
                let (s, c) = (-side * sweep * i as f64 / ROUND_STEPS as f64).sin_cos();
                [
                    center[0] + from[0] * c - from[1] * s,
                    center[1] + from[0] * s + from[1] * c,
                ]
            })
            .collect(),
    )
}

/// `y` 방향으로 `r`인 둥근 구석이 높이 `up`에서 안으로 들어오는 거리.
fn creep(r: f64, up: f64) -> f64 {
    if up >= r {
        0.0
    } else {
        r - (r * r - (r - up).powi(2)).max(0.0).sqrt()
    }
}

impl Tray {
    /// 치수를 모두 `k`배 한다. 성형 크기를 구할 때 쓴다.
    pub fn scaled(&self, k: f64) -> Self {
        let plan = match self.plan {
            Plan::Polygon {
                sides,
                diameter,
                corner,
            } => Plan::Polygon {
                sides,
                diameter: diameter * k,
                corner: corner * k,
            },
            Plan::Rectangle {
                width,
                depth,
                corner,
            } => Plan::Rectangle {
                width: width * k,
                depth: depth * k,
                corner: corner * k,
            },
            Plan::Ellipse { width, depth } => Plan::Ellipse {
                width: width * k,
                depth: depth * k,
            },
            Plan::Drawn {
                ref outline,
                corner,
            } => Plan::Drawn {
                outline: outline.iter().map(|p| p.map(|v| v * k)).collect(),
                corner: corner * k,
            },
        };
        Self {
            plan,
            height: self.height * k,
            lean_deg: self.lean_deg,
            wall: self.wall * k,
            floor: self.floor * k,
            lip: self.lip * k,
            fillet: self.fillet * k,
            edge: self.edge * k,
            dividers: self.dividers.as_ref().map(|d| Dividers {
                height: d.height * k,
                thickness: d.thickness * k,
                corner: d.corner * k,
                cuts: d.cuts.iter().map(|c| Cut { at: c.at * k, ..*c }).collect(),
            }),
        }
    }

    pub(crate) fn lean(&self) -> f64 {
        self.lean_deg.to_radians()
    }

    /// 수평으로 잰 벽 두께.
    fn across(&self) -> f64 {
        self.wall / self.lean().cos()
    }

    /// 높이 `y`에서 바깥 면이 입구 둘레보다 나간 거리.
    pub(crate) fn outer_at(&self, y: f64) -> f64 {
        let lean = self.lean();
        // 벌어진 벽의 입구를 둥글리면 가장 넓은 곳이 깎인다. 그만큼 내보내 입구 크기를 지킨다.
        let shaved = if lean > 0.0 {
            self.lip * (lean.tan() + 1.0 / lean.cos() - 1.0)
        } else {
            0.0
        };
        (y - self.height) * lean.tan() + shaved
    }

    /// 높이 `y`에서 안쪽 면의 자리. 바닥과 만나는 구석은 둥글리지 않았다.
    pub(crate) fn inner_at(&self, y: f64) -> f64 {
        self.outer_at(y) - self.across()
    }

    /// 안쪽 구석을 둥글린 면의 자리.
    fn hollow_at(&self, y: f64) -> f64 {
        let (r, lean) = (self.fillet, self.lean());
        let center = [
            self.inner_at(self.floor + r) - r / lean.cos(),
            self.floor + r,
        ];
        if r == 0.0 || y >= center[1] - r * lean.sin() {
            self.inner_at(y)
        } else {
            center[0] + (r * r - (y - center[1]).powi(2)).max(0.0).sqrt()
        }
    }

    /// 안쪽 구석의 둥근 부분이 끝나는 높이.
    fn hollow_top(&self) -> f64 {
        self.floor + self.fillet * (1.0 - self.lean().sin())
    }

    fn check(&self) -> Result<(), GeometryError> {
        positive(self.height, "높이")?;
        positive(self.wall, "벽 두께")?;
        positive(self.floor, "바닥 두께")?;
        for (value, name) in [
            (self.lip, "입구 둥글기"),
            (self.fillet, "안쪽 구석 둥글기"),
            (self.edge, "밑 모서리 둥글기"),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                return Err(GeometryError::InvalidDimension(name));
            }
        }
        if !(-80.0..=80.0).contains(&self.lean_deg) {
            return Err(GeometryError::InvalidDimension("벽 기울기"));
        }
        if self.floor >= self.height {
            return Err(unformable("바닥 두께가 높이보다 얇아야 합니다"));
        }
        if self.lip > self.wall / 2.0 + 1e-9 {
            return Err(unformable(format!(
                "입구 둥글기는 벽 두께의 절반인 {:.1} mm까지입니다",
                self.wall / 2.0
            )));
        }
        Ok(())
    }

    /// 바깥 밑에서 올라가 입구를 넘어 안쪽 벽이 시작되는 곳까지의 단면.
    fn shell(&self) -> Result<Vec<P>, GeometryError> {
        let h = self.height;
        let [foot, top, inner] = [
            [self.outer_at(0.0), 0.0],
            [self.outer_at(h), h],
            [self.inner_at(h), h],
        ];
        let below = [self.inner_at(0.0), 0.0];
        let slant = h / self.lean().cos();
        let too_low = || unformable("벽이 낮아 밑 모서리와 입구를 이만큼 둥글릴 수 없습니다");
        let half = [slant / 2.0, f64::INFINITY];
        let mut line = rounded(
            [foot[0] - 1.0, 0.0],
            foot,
            top,
            self.edge,
            [f64::INFINITY, half[0]],
        )
        .ok_or_else(too_low)?;
        line.extend(rounded(foot, top, inner, self.lip, half).ok_or_else(too_low)?);
        line.extend(
            rounded(top, inner, below, self.lip, [f64::INFINITY, half[0]]).ok_or_else(too_low)?,
        );
        line.dedup_by(|a, b| dot(sub(*a, *b), sub(*a, *b)) < 1e-12);
        Ok(line)
    }

    /// 바닥에서 `top`까지 안쪽 면을 나눌 높이. 칸막이 윗면을 `round`로 둥글리면 그만큼 더 나눈다.
    fn levels(&self, top: f64, round: f64) -> Vec<f64> {
        let mut levels = vec![self.floor, top];
        if self.fillet > 0.0 {
            let end = FRAC_PI_2 + (-self.lean()).max(0.0);
            levels.extend((1..=FILLET_STEPS).map(|i| {
                self.floor + self.fillet * (1.0 - (end * i as f64 / FILLET_STEPS as f64).cos())
            }));
            levels.push(self.hollow_top());
        }
        if round > 0.0 {
            levels.extend(
                (0..ROUND_STEPS).map(|i| {
                    top - round * (1.0 - (FRAC_PI_2 * i as f64 / ROUND_STEPS as f64).sin())
                }),
            );
        }
        levels.retain(|&y| y <= top);
        levels.sort_by(f64::total_cmp);
        levels.dedup_by(|a, b| *a - *b < 1e-6);
        // 거의 같은 높이를 합치다가 정확한 끝이 밀리지 않게 한다.
        *levels.last_mut().expect("바닥은 늘 있다") = top;
        levels
    }

    pub(crate) fn ring(&self, contour: &Contour, d: f64) -> Result<Vec<P>, GeometryError> {
        contour.ring(d).ok_or_else(|| {
            unformable(if d > 0.0 {
                "벽이 오므라들며 넓어진 바닥 쪽에서 둘레가 겹칩니다. 기울기를 줄이거나 좁은 곳을 넓혀 주세요"
            } else {
                "안쪽이 너무 좁습니다. 벽 두께, 기울기나 안쪽 구석 둥글기를 줄이거나 크기를 키워 주세요"
            })
        })
    }

    /// 단면의 점마다 고리를 만들어 양 끝을 막는다.
    fn solid(&self, contour: &Contour, line: &[P]) -> Result<TriangleMesh, GeometryError> {
        let rings = line
            .iter()
            .map(|p| self.ring(contour, p[0]))
            .collect::<Result<Vec<_>, _>>()?;
        let caps = [&rings[0], &rings[rings.len() - 1]].map(|ring| triangulate(ring));
        let [first, last] = caps;
        let lifted: Vec<_> = rings.iter().zip(line).map(|(r, p)| lift(r, p[1])).collect();
        Ok(loft_between(&lifted, [&first?, &last?]))
    }

    /// 칸막이 윗면을 둥글리는 반지름. 평평한 곳을 조금 남긴다.
    fn crest(&self, dividers: &Dividers) -> f64 {
        self.lip.min(0.45 * dividers.thickness)
    }

    pub(crate) fn layout(&self) -> Result<Option<(&Dividers, Layout)>, GeometryError> {
        let Some(dividers) = self.dividers.as_ref().filter(|d| !d.cuts.is_empty()) else {
            return Ok(None);
        };
        positive(dividers.height, "칸막이 높이")?;
        positive(dividers.thickness, "칸막이 두께")?;
        if !(dividers.corner.is_finite() && dividers.corner >= 0.0) {
            return Err(GeometryError::InvalidDimension("칸 구석 둥글기"));
        }
        let shell = self.shell()?;
        let most = shell[shell.len() - 1][1] - CLEAR_MM;
        if dividers.height > most {
            return Err(unformable(format!(
                "칸막이는 입구보다 낮아야 합니다. 바닥 밑에서 잰 높이로 {:.1} mm까지 됩니다",
                (most * 10.0).floor() / 10.0
            )));
        }
        let rise = self.fillet.max(self.hollow_top() - self.floor);
        let least = self.floor + rise + self.crest(dividers);
        if dividers.height <= least {
            return Err(unformable(format!(
                "칸막이가 너무 낮습니다. 바닥과 안쪽 구석 둥글기 위로 올라오게 {:.1} mm보다 높여 주세요",
                (least * 10.0).ceil() / 10.0
            )));
        }
        let mut layout = Layout {
            lines: Vec::new(),
            parents: Vec::new(),
            cells: vec![Vec::new()],
        };
        for (i, cut) in dividers.cuts.iter().enumerate() {
            if !(cut.angle_deg.is_finite() && cut.at.is_finite()) {
                return Err(GeometryError::InvalidDimension("칸막이 자리"));
            }
            let parent = layout
                .cells
                .get(cut.cell)
                .cloned()
                .ok_or_else(|| unformable(format!("칸막이 {}이 나눌 칸이 없습니다", i + 1)))?;
            let (s, c) = cut.angle_deg.to_radians().sin_cos();
            layout.lines.push(Line {
                normal: [s, -c],
                at: cut.at,
            });
            let side = |s: f64| [parent.clone(), vec![(i, s)]].concat();
            layout.cells[cut.cell] = side(-1.0);
            layout.cells.push(side(1.0));
            layout.parents.push(parent);
        }
        Ok(Some((dividers, layout)))
    }

    /// 칸막이마다 높이 `y`에서 가운데 선의 두 끝.
    pub(crate) fn spans(
        &self,
        contour: &Contour,
        dividers: &Dividers,
        layout: &Layout,
        y: f64,
    ) -> Result<Vec<[P; 2]>, GeometryError> {
        let ring = self.ring(contour, self.inner_at(y))?;
        let half = dividers.thickness / 2.0;
        layout
            .lines
            .iter()
            .zip(&layout.parents)
            .enumerate()
            .map(|(i, (line, parent))| {
                let missing = || {
                    unformable(format!(
                        "칸막이 {}이 나눌 칸을 지나지 않습니다. 자리를 옮겨 주세요",
                        i + 1
                    ))
                };
                let room = clip(&ring, layout, parent, half, 0.0).ok_or_else(missing)?;
                let points: Vec<P> = room.iter().map(|v| v.at).collect();
                let along = [-line.normal[1], line.normal[0]];
                let mut ends = Vec::new();
                for (j, &a) in points.iter().enumerate() {
                    let b = points[(j + 1) % points.len()];
                    let [da, db] = [a, b].map(|p| dot(p, line.normal) - line.at);
                    if (da < 0.0) != (db < 0.0) {
                        ends.push(lerp(a, b, da / (da - db)));
                    }
                }
                ends.sort_by(|a, b| dot(*a, along).total_cmp(&dot(*b, along)));
                <[P; 2]>::try_from(ends).map_err(|ends| {
                    if ends.is_empty() {
                        missing()
                    } else {
                        unformable(format!(
                            "칸막이 {}이 벽을 여러 번 지납니다. 오목한 곳을 비껴 옮겨 주세요",
                            i + 1
                        ))
                    }
                })
            })
            .collect()
    }

    /// 칸마다 비어 있는 공간. 윗면은 칸막이 높이에서 평평하다.
    fn pockets(&self, contour: &Contour) -> Result<Vec<(Vec<P>, TriangleMesh)>, GeometryError> {
        let Some((dividers, layout)) = self.layout()? else {
            return Ok(Vec::new());
        };
        self.spans(contour, dividers, &layout, dividers.height)?;
        let crest = self.crest(dividers);
        let levels = self.levels(dividers.height, crest);
        let half = dividers.thickness / 2.0;
        // 높이마다 벽의 자리, 칸막이 면의 자리, 칸 구석의 반지름
        let layers = levels
            .iter()
            .map(|&y| {
                let inset = creep(self.fillet, y - self.floor);
                let wall = self.hollow_at(y);
                let radius = (dividers.corner - inset).max(MIN_RADIUS_MM);
                let face = half + inset - creep(crest, dividers.height - y);
                Ok((
                    self.ring(contour, wall)?,
                    contour.ring(wall - radius),
                    face,
                    radius,
                ))
            })
            .collect::<Result<Vec<_>, GeometryError>>()?;
        layout
            .cells
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let narrow = || {
                    unformable(format!(
                        "{}번 칸이 너무 좁습니다. 칸막이를 옮기거나 칸 구석과 안쪽 구석의 둥글기를 줄여 주세요",
                        i + 1
                    ))
                };
                let loops = layers
                    .iter()
                    .map(|(wall, centers, face, radius)| {
                        let centers = centers.as_ref()?;
                        cell_loop(wall, centers, &layout, cell, *face, *radius)
                    })
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(narrow)?;
                if loops.iter().any(|l| l.sides != loops[0].sides) {
                    return Err(narrow());
                }
                // 윗면의 둥근 부분이 시작되는 층
                let seen = levels.partition_point(|&y| y < dividers.height - crest - 1e-6);
                let outline = loops[seen].points();
                let mesh = stack(&loops, &levels).map_err(|_| narrow())?;
                if mesh.validate().is_err() || mesh.volume() <= 0.0 {
                    return Err(narrow());
                }
                Ok((outline, mesh))
            })
            .collect()
    }

    /// 칸막이가 있으면 그 높이까지 흙을 채운 모양과, 칸마다 비울 공간.
    pub fn mesh(&self) -> Result<TriangleMesh, GeometryError> {
        self.check()?;
        let contour = self.plan.contour()?;
        let mut line = self.shell()?;
        let last = line[line.len() - 1][1];
        let dividers = self.layout()?;
        let floor = dividers.as_ref().map_or(self.floor, |(d, _)| d.height);
        if dividers.is_none() && self.hollow_top() > last - 1e-6 {
            return Err(unformable(
                "벽이 낮아 안쪽 구석을 이만큼 둥글릴 수 없습니다",
            ));
        }
        let inside = if dividers.is_some() {
            vec![floor]
        } else {
            self.levels(last, 0.0)
        };
        let below = inside.iter().rev().filter(|&&y| y < last - 1e-6);
        line.extend(below.map(|&y| [self.hollow_at(y), y]));
        let mut mesh = self.solid(&contour, &line)?;
        let pockets = self.pockets(&contour)?;
        if pockets.is_empty() {
            return Ok(mesh);
        }
        for (_, pocket) in &pockets {
            mesh = boolean(&mesh, pocket, BooleanOp::Difference, false)?;
        }
        tidy(&mesh)
    }

    /// 입구까지 가득 채울 수 있는 안쪽 공간을 이루는 조각. 서로 겹치지 않는다.
    fn spaces(&self) -> Result<Vec<TriangleMesh>, GeometryError> {
        self.check()?;
        let contour = self.plan.contour()?;
        let shell = self.shell()?;
        let brink = shell
            .iter()
            .rposition(|p| p[1] > self.height - 1e-9)
            .expect("입구가 가장 높다");
        let last = shell[shell.len() - 1][1];
        let floor = self.layout()?.map_or(self.floor, |(d, _)| d.height);
        let mut line: Vec<P> = self
            .levels(last, 0.0)
            .into_iter()
            .filter(|&y| y > floor + 1e-6 && y < last - 1e-6)
            .map(|y| [self.hollow_at(y), y])
            .collect();
        line.insert(0, [self.hollow_at(floor), floor]);
        line.extend(shell[brink..].iter().rev());
        let mut spaces = vec![self.solid(&contour, &line)?];
        spaces.extend(self.pockets(&contour)?.into_iter().map(|(_, mesh)| mesh));
        Ok(spaces)
    }

    /// 입구까지 가득 채운 부피.
    pub fn capacity(&self) -> Result<f64, GeometryError> {
        Ok(self.spaces()?.iter().map(TriangleMesh::volume).sum())
    }

    /// 안쪽 공간. 벽과 닿는 면은 기물과 같은 점을 쓴다.
    pub fn cavity(&self) -> Result<TriangleMesh, GeometryError> {
        let mut spaces = self.spaces()?.into_iter();
        let first = spaces.next().expect("위쪽 공간은 늘 있다");
        spaces.try_fold(first, |all, one| {
            boolean(&all, &one, BooleanOp::Union, false)
        })
    }

    pub fn plan_view(&self) -> Result<TrayPlan, GeometryError> {
        self.check()?;
        let contour = self.plan.contour()?;
        let cells = self
            .pockets(&contour)?
            .into_iter()
            .map(|(outline, mesh)| Cell {
                outline: flat(&outline),
                volume: mesh.volume(),
            })
            .collect();
        let cuts = match self.layout()? {
            Some((dividers, layout)) => self
                .spans(&contour, dividers, &layout, dividers.height)?
                .iter()
                .map(|ends| ends.map(|p| [p[0], -p[1]]))
                .collect(),
            None => Vec::new(),
        };
        Ok(TrayPlan {
            rim: flat(&self.ring(&contour, 0.0)?),
            cells,
            cuts,
        })
    }
}

/// 자른 다각형의 꼭짓점. `side`는 여기서 다음 점까지의 변이 놓인 칸막이이고 벽이면 `None`이다.
#[derive(Clone, Copy)]
struct Vertex {
    at: P,
    side: Option<usize>,
}

/// 벽에서 칸막이로 둘러싸인 칸만 남긴다. 칸막이 면은 `face + inset`만큼 물러난다.
///
/// 칸이 사라지거나 여러 조각으로 나뉘면 `None`.
fn clip(ring: &[P], layout: &Layout, walls: &Walls, face: f64, inset: f64) -> Option<Vec<Vertex>> {
    let mut room: Vec<Vertex> = ring.iter().map(|&at| Vertex { at, side: None }).collect();
    for &(index, sign) in walls {
        let line = &layout.lines[index];
        let gap: Vec<f64> = room
            .iter()
            .map(|v| sign * (dot(v.at, line.normal) - line.at) - face - inset)
            .collect();
        let n = room.len();
        let crossings = (0..n)
            .filter(|&i| (gap[i] >= 0.0) != (gap[(i + 1) % n] >= 0.0))
            .count();
        if crossings == 0 && gap[0] >= 0.0 {
            continue;
        }
        if crossings != 2 {
            return None;
        }
        let mut next = Vec::with_capacity(n);
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (room[i], room[j]);
            if gap[i] >= 0.0 {
                next.push(a);
            }
            if (gap[i] >= 0.0) != (gap[j] >= 0.0) {
                next.push(Vertex {
                    at: lerp(a.at, b.at, gap[i] / (gap[i] - gap[j])),
                    side: if gap[i] >= 0.0 { Some(index) } else { a.side },
                });
            }
        }
        room = next;
    }
    Some(room)
}

/// 고리에서 `p`와 가장 가까운 점과 그 위치.
fn nearest(ring: &[P], p: P) -> (f64, P) {
    let n = ring.len();
    let mut best = (f64::INFINITY, 0.0, ring[0]);
    for (i, &a) in ring.iter().enumerate() {
        let along = sub(ring[(i + 1) % n], a);
        let t = (dot(sub(p, a), along) / dot(along, along)).clamp(0.0, 1.0);
        let q = lerp(a, ring[(i + 1) % n], t);
        let far = dot(sub(p, q), sub(p, q));
        if far < best.0 {
            best = (far, i as f64 + t, q);
        }
    }
    (best.1, best.2)
}

/// 한 높이에서 칸의 둘레. `centers`는 벽을 구석 반지름만큼 안으로 옮긴 고리다.
fn cell_loop(
    wall: &[P],
    centers: &[P],
    layout: &Layout,
    cell: &Walls,
    face: f64,
    radius: f64,
) -> Option<Loop> {
    let room = clip(centers, layout, cell, face, radius)?;
    let n = room.len();
    let mut corners: Vec<usize> = (0..n)
        .filter(|&i| room[(i + n - 1) % n].side != room[i].side)
        .collect();
    // 칸막이는 한 칸에 한 번만 나오므로 번호가 가장 작은 것에서 시작하면 층마다 순서가 같다.
    let first = (0..corners.len())
        .filter(|&j| room[corners[j]].side.is_some())
        .min_by_key(|&j| room[corners[j]].side)?;
    corners.rotate_left(first);
    if corners.len() < 2 {
        return None;
    }
    let around = wall.len() as f64;
    // 둥근 구석이 칸막이나 벽에 닿는 점
    let foot = |center: P, side: Option<usize>| match side {
        None => nearest(wall, center),
        Some(index) => {
            let line = &layout.lines[index];
            let sign = cell
                .iter()
                .find(|w| w.0 == index)
                .expect("칸을 두른 칸막이")
                .1;
            let move_by = line.at + sign * face - dot(center, line.normal);
            (0.0, [0, 1].map(|k| center[k] + line.normal[k] * move_by))
        }
    };
    let mut arcs = Vec::with_capacity(corners.len());
    let mut feet = Vec::with_capacity(corners.len());
    for &i in &corners {
        let center = room[i].at;
        let before = foot(center, room[(i + n - 1) % n].side);
        let after = foot(center, room[i].side);
        let polar = |p: P| {
            let v = sub(p, center);
            (v[1].atan2(v[0]), dot(v, v).sqrt())
        };
        let ((a, ra), (b, rb)) = (polar(before.1), polar(after.1));
        let sweep = (b - a).rem_euclid(TAU);
        if sweep > 0.95 * std::f64::consts::PI {
            return None;
        }
        let mut arc: Vec<P> = (0..=CORNER_STEPS)
            .map(|k| {
                let t = k as f64 / CORNER_STEPS as f64;
                let (s, c) = (a + sweep * t).sin_cos();
                let r = ra + (rb - ra) * t;
                [center[0] + r * c, center[1] + r * s]
            })
            .collect();
        arc[0] = before.1;
        arc[CORNER_STEPS] = after.1;
        arcs.push(arc);
        feet.push((before, after));
    }
    let count = corners.len();
    let mut runs = Vec::with_capacity(count);
    for j in 0..count {
        let (start, end) = (feet[j].1, feet[(j + 1) % count].0);
        let mut run = vec![start];
        let mut stop = 1.0;
        if room[corners[j]].side.is_none() {
            stop = end.0;
            if stop < start.0 {
                stop += around;
            }
            // 구석이 서로 지나치면 거의 한 바퀴를 돌게 된다.
            let steps = (corners[(j + 1) % count] + n - corners[j]) % n;
            if stop - start.0 > steps as f64 + around / 2.0 {
                return None;
            }
            let mut u = start.0.floor() + 1.0;
            while u < stop - 1e-9 {
                if u > start.0 + 1e-9 {
                    run.push((u, wall[u as usize % wall.len()]));
                }
                u += 1.0;
            }
        }
        run.push((stop, end.1));
        runs.push(run);
    }
    Some(Loop {
        sides: corners.iter().map(|&i| room[i].side).collect(),
        arcs,
        runs,
        around,
    })
}

impl Loop {
    fn points(&self) -> Vec<P> {
        let mut out = Vec::new();
        for (arc, run) in self.arcs.iter().zip(&self.runs) {
            out.extend(arc);
            out.extend(run[1..run.len() - 1].iter().map(|r| r.1));
        }
        out
    }
}

/// 층들을 이어 양 끝이 막힌 솔리드를 만든다. 벽을 따라가는 점의 개수는 층마다 달라도 된다.
fn stack(loops: &[Loop], levels: &[f64]) -> Result<TriangleMesh, GeometryError> {
    let rings: Vec<Vec<P>> = loops.iter().map(Loop::points).collect();
    let mut mesh = TriangleMesh::default();
    let mut starts = Vec::with_capacity(rings.len());
    for (ring, &y) in rings.iter().zip(levels) {
        starts.push(mesh.positions.len() as u32);
        mesh.positions.extend(lift(ring, y));
    }
    let around = |l: usize, i: u32| starts[l] + i % rings[l].len() as u32;
    for l in 0..loops.len() - 1 {
        let (mut a, mut b) = (0u32, 0u32);
        for (j, (low, high)) in loops[l].runs.iter().zip(&loops[l + 1].runs).enumerate() {
            for _ in 1..loops[l].arcs[j].len() {
                let [p, q] = [around(l, a), around(l, a + 1)];
                let [r, s] = [around(l + 1, b), around(l + 1, b + 1)];
                mesh.indices.push([p, q, r]);
                mesh.indices.push([q, s, r]);
                (a, b) = (a + 1, b + 1);
            }
            // 같은 자리의 점끼리 만나도록 뒤처진 쪽을 먼저 옮긴다. 둘레의 시작점을 넘은 층은 한 바퀴를 맞춘다.
            let shift = ((low[0].0 - high[0].0) / loops[l].around).round() * loops[l].around;
            let (mut i, mut k) = (0, 0);
            while i + 1 < low.len() || k + 1 < high.len() {
                let step_low = k + 1 >= high.len()
                    || (i + 1 < low.len() && low[i + 1].0 <= high[k + 1].0 + shift);
                let (p, r) = (around(l, a), around(l + 1, b));
                if step_low {
                    mesh.indices.push([p, around(l, a + 1), r]);
                    (a, i) = (a + 1, i + 1);
                } else {
                    mesh.indices.push([p, around(l + 1, b + 1), r]);
                    (b, k) = (b + 1, k + 1);
                }
            }
        }
    }
    let last = rings.len() - 1;
    let floor = triangulate(&rings[0])?;
    let lid = triangulate(&rings[last])?;
    mesh.indices
        .extend(floor.iter().map(|&[i, j, k]| [i, k, j]));
    let top = starts[last];
    mesh.indices.extend(lid.iter().map(|t| t.map(|i| top + i)));
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    pub(crate) fn plate() -> Tray {
        Tray {
            plan: Plan::Rectangle {
                width: 260.0,
                depth: 190.0,
                corner: 40.0,
            },
            height: 26.0,
            lean_deg: 10.0,
            wall: 6.0,
            floor: 6.0,
            lip: 3.0,
            fillet: 8.0,
            edge: 2.0,
            dividers: Some(Dividers {
                height: 20.0,
                thickness: 6.0,
                corner: 14.0,
                cuts: vec![
                    Cut {
                        cell: 0,
                        angle_deg: 0.0,
                        at: -15.0,
                    },
                    Cut {
                        cell: 0,
                        angle_deg: 90.0,
                        at: 0.0,
                    },
                ],
            }),
        }
    }

    fn plain(plan: Plan) -> Tray {
        Tray {
            plan,
            height: 60.0,
            lean_deg: 0.0,
            wall: 5.0,
            floor: 5.0,
            lip: 0.0,
            fillet: 0.0,
            edge: 0.0,
            dividers: None,
        }
    }

    #[test]
    fn square_walls_match_the_open_box() {
        let tray = plain(Plan::Rectangle {
            width: 90.0,
            depth: 70.0,
            corner: 0.0,
        });
        let mesh = tray.mesh().unwrap();
        assert_eq!(mesh.validate(), Ok(()));
        let exact = 90.0 * 70.0 * 60.0 - 80.0 * 60.0 * 55.0;
        assert!((mesh.volume() - exact).abs() < 1e-6);
        assert!((tray.capacity().unwrap() - 80.0 * 60.0 * 55.0).abs() < 1e-6);
    }

    #[test]
    fn leaning_round_wall_is_a_cone() {
        let tray = Tray {
            lean_deg: 20.0,
            ..plain(Plan::Ellipse {
                width: 120.0,
                depth: 120.0,
            })
        };
        let t = 20f64.to_radians().tan();
        let cone = |r: f64, h: f64| {
            let s = r - h * t;
            PI * h / 3.0 * (r * r + r * s + s * s)
        };
        let across = 5.0 / 20f64.to_radians().cos();
        let exact = cone(60.0, 60.0) - cone(60.0 - across, 55.0);
        assert!((tray.mesh().unwrap().volume() / exact - 1.0).abs() < 1e-3);
    }

    #[test]
    fn plate_cells_are_closed_and_hold_what_the_solid_leaves() {
        let tray = plate();
        let mesh = tray.mesh().unwrap();
        assert_eq!(mesh.validate(), Ok(()));
        assert_eq!(mesh.shell_volumes().len(), 1);
        let (lo, hi) = mesh.bounds().unwrap();
        assert!((hi[0] - lo[0] - 260.0).abs() < 0.2, "{lo:?} {hi:?}");
        assert!((hi[1] - lo[1] - 26.0).abs() < 1e-9);
        let view = tray.plan_view().unwrap();
        assert_eq!(view.cells.len(), 3);
        // 앞쪽 칸이 가장 크고 뒤쪽 두 칸은 같다.
        let volumes: Vec<f64> = view.cells.iter().map(|c| c.volume).collect();
        assert!(volumes[1] > 1.5 * volumes[0], "{volumes:?}");
        assert!((volumes[0] / volumes[2] - 1.0).abs() < 1e-3, "{volumes:?}");
        assert!(view.cells[0]
            .outline
            .iter()
            .all(|p| p[0] < 0.0 && p[1] < -15.0));
        // 바깥 모양의 부피 = 흙 + 담기는 공간
        let mut full = tray.clone();
        full.dividers = None;
        let whole = |t: &Tray| t.mesh().unwrap().volume() + t.capacity().unwrap();
        assert!((whole(&tray) / whole(&full) - 1.0).abs() < 1e-6);
        let cavity = tray.cavity().unwrap();
        assert_eq!(cavity.validate(), Ok(()));
        assert!((cavity.volume() / tray.capacity().unwrap() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn many_shapes_and_layouts_stay_closed() {
        let plans = [
            Plan::Rectangle {
                width: 240.0,
                depth: 180.0,
                corner: 0.0,
            },
            Plan::Rectangle {
                width: 240.0,
                depth: 180.0,
                corner: 90.0,
            },
            Plan::Polygon {
                sides: 6,
                diameter: 220.0,
                corner: 12.0,
            },
            Plan::Ellipse {
                width: 260.0,
                depth: 190.0,
            },
            Plan::Drawn {
                outline: vec![
                    [-120., -70.],
                    [-60., -100.],
                    [0., -75.],
                    [60., -100.],
                    [120., -70.],
                    [110., 80.],
                    [-110., 80.],
                ],
                corner: 35.0,
            },
        ];
        let layouts: [&[(usize, f64, f64)]; 5] = [
            &[],
            &[(0, 90.0, 0.0)],
            &[(0, 0.0, 5.0), (0, 90.0, 10.0), (1, 90.0, -10.0)],
            &[(0, 90.0, -40.0), (1, 90.0, 40.0)],
            &[(0, 35.0, 0.0), (1, 120.0, 10.0)],
        ];
        for (p, plan) in plans.iter().enumerate() {
            for (l, layout) in layouts.iter().enumerate() {
                for lean_deg in [-12.0, 0.0, 9.3, 25.0] {
                    let mut tray = plate();
                    tray.plan = plan.clone();
                    tray.lean_deg = lean_deg;
                    tray.height = 34.0;
                    let dividers = tray.dividers.as_mut().unwrap();
                    dividers.height = 26.0;
                    dividers.cuts = layout
                        .iter()
                        .map(|&(cell, angle_deg, at)| Cut {
                            cell,
                            angle_deg,
                            at,
                        })
                        .collect();
                    let name = format!("바닥 {p}, 칸 {l}, 기울기 {lean_deg}");
                    let mesh = tray.mesh().unwrap_or_else(|e| panic!("{name}: {e}"));
                    assert_eq!(mesh.validate(), Ok(()), "{name}");
                    assert_eq!(mesh.shell_volumes().len(), 1, "{name}");
                    let mut open = tray.clone();
                    open.dividers = None;
                    let whole = |t: &Tray| t.mesh().unwrap().volume() + t.capacity().unwrap();
                    assert!((whole(&tray) / whole(&open) - 1.0).abs() < 1e-5, "{name}");
                }
            }
        }
    }

    #[test]
    fn impossible_plates_say_why() {
        let reason = |edit: fn(&mut Tray)| {
            let mut tray = plate();
            edit(&mut tray);
            tray.mesh().unwrap_err().to_string()
        };
        assert!(reason(|t| t.lip = 4.0).contains("절반"));
        assert!(reason(|t| t.dividers.as_mut().unwrap().height = 25.0).contains("입구보다 낮아야"));
        assert!(reason(|t| t.dividers.as_mut().unwrap().height = 12.0).contains("너무 낮습니다"));
        assert!(
            reason(|t| t.dividers.as_mut().unwrap().cuts[0].at = 200.0).contains("지나지 않습니다")
        );
        assert!(reason(|t| t.dividers.as_mut().unwrap().cuts[1].at = 108.0).contains("3번 칸"));
        assert!(reason(|t| t.dividers.as_mut().unwrap().cuts[1].cell = 5).contains("칸이 없습니다"));
        assert!(reason(|t| t.fillet = 90.0).len() > 5);
    }
}
