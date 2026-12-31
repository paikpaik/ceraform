//! 작업 지시서에 적을, 이 기물을 빚고 유약을 입히는 데 필요한 값.

use crate::join::placed;
use crate::lid::body;
use crate::model::{foundation, size_of, unfold, Basis, SeamChoice};
use crate::surface::{build_glazed, build_surface};
use crate::wheel::{section_drawing, section_of};
use crate::{build_mesh, inspect_object, AppError, Inspection, Size};
use ceramic_domain::{
    BooleanOperation, Clay, Coat, CoatArea, FeetForm, Generator, LegShape, SceneObject, Transform,
};
use ceramic_geometry::{self as geo, Align, Area, Drawing, Line, Piece, TriangleMesh};
use serde::Serialize;

/// 치수는 모두 성형 크기(mm)다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Making {
    pub inspection: Inspection,
    /// 가장 얇은 곳과 두꺼운 곳. 코일처럼 따로 정하지 않은 기물은 `None`.
    pub wall_mm: Option<[f64; 2]>,
    pub floor_mm: Option<f64>,
    /// 몸통에 붙이거나 뚫는 것
    pub attached: Vec<Attached>,
    /// 유약마다 초벌 기물에서 덮는 넓이
    pub coat_cm2: Vec<f64>,
    /// 판에서 잘라 낼 조각
    #[serde(skip)]
    pub pieces: Vec<Piece>,
}

/// 똑같은 것은 `count`로 센다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attached {
    pub name: String,
    pub count: u32,
    #[serde(flatten)]
    pub kind: AttachedKind,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AttachedKind {
    Handle {
        length_mm: f64,
        /// 시작과 끝의 `[폭, 두께]`
        start_mm: [f64; 2],
        end_mm: [f64; 2],
        /// 붙는 두 자리의 높이. 낮은 쪽부터.
        at_mm: [f64; 2],
    },
    Spout {
        length_mm: f64,
        base_mm: f64,
        tip_mm: f64,
        wall_mm: f64,
        /// 뿌리의 가운데 높이
        at_mm: f64,
    },
    Ring {
        width_mm: f64,
        height_mm: f64,
    },
    Legs {
        shape: LegShape,
        legs: u32,
        width_mm: f64,
        tip_mm: f64,
        thickness_mm: f64,
        height_mm: f64,
    },
    Hole {
        diameter_mm: f64,
    },
    Other {
        size: Size,
        /// 붙이지 않고 깎아 내는지
        cut: bool,
    },
}

pub fn making(object: &SceneObject, clay: &Clay, seam: SeamChoice) -> Result<Making, AppError> {
    let k = clay.forming_scale();
    let base = foundation(&object.generator);
    let mesh = build_mesh(&object.generator)?;
    let low = mesh.bounds().map_or(0.0, |(lo, _)| lo[1]);
    let (wall, floor) = walls(base)?;
    // 펼칠 수 없는 기물에는 재단할 조각이 없다.
    let mut pieces = unfold(base, Basis::Forming, clay, seam).unwrap_or_default();
    let mut attached = Vec::new();
    gather(
        &object.generator,
        &Transform::IDENTITY,
        &mut |name, generator, at, cut| {
            let kind = kind_of(generator, at, low, k, cut)?;
            if !cut && matches!(kind, AttachedKind::Other { .. }) {
                if let Ok(cuts) = unfold(generator, Basis::Forming, clay, seam) {
                    pieces.extend(cuts.into_iter().map(|piece| Piece {
                        name: format!("{name} {}", piece.name),
                        ..piece
                    }));
                }
            }
            add(&mut attached, name, kind);
            Ok(())
        },
    )?;
    Ok(Making {
        inspection: inspect_object(object, clay)?,
        wall_mm: wall.map(|w| w.map(|v| v * k)),
        floor_mm: floor.map(|v| v * k),
        attached,
        coat_cm2: coat_areas(object, clay)?,
        pieces,
    })
}

/// 완성 크기의 벽과 바닥 두께.
fn walls(base: &Generator) -> Result<(Option<[f64; 2]>, Option<f64>), AppError> {
    let even = |wall: f64| Some([wall, wall]);
    Ok(match *base {
        Generator::Wheel {
            ref inner, wall_mm, ..
        } => {
            let wheel = section_of(base)?;
            let floor = Some(wheel.floor - wheel.recess);
            if inner.is_none() {
                return Ok((even(wall_mm), floor));
            }
            let depth = wheel.height() - wheel.floor;
            let spots =
                [0.35, 0.5, 0.65, 0.8, 0.9].map(|t| wheel.wall_at(wheel.floor + depth * t).0);
            let thin = spots.into_iter().fold(f64::MAX, f64::min);
            (Some([thin, spots.into_iter().fold(0.0, f64::max)]), floor)
        }
        Generator::Freeform {
            wall_mm,
            rim_mm,
            floor_mm,
            ..
        } => {
            let rim = rim_mm.unwrap_or(wall_mm);
            (Some([wall_mm.min(rim), wall_mm.max(rim)]), Some(floor_mm))
        }
        Generator::Tray {
            wall_mm, floor_mm, ..
        } => (even(wall_mm), Some(floor_mm)),
        Generator::Box {
            wall_mm: Some(wall),
            ..
        }
        | Generator::Cylinder {
            wall_mm: Some(wall),
            ..
        } => (even(wall), Some(wall)),
        Generator::Bowl { wall_mm, .. } => (even(wall_mm), Some(wall_mm)),
        Generator::Coil { base_mm, .. } => (None, Some(base_mm)),
        Generator::Extrusion { thickness_mm, .. } | Generator::Lid { thickness_mm, .. } => {
            (None, Some(thickness_mm))
        }
        _ => (None, None),
    })
}

type Visit<'a> = dyn FnMut(&str, &Generator, &Transform, bool) -> Result<(), AppError> + 'a;

/// 바탕이 되는 형상을 뺀 파트를 붙인 차례대로 찾는다.
fn gather(generator: &Generator, at: &Transform, visit: &mut Visit) -> Result<(), AppError> {
    match generator {
        Generator::Boolean {
            operation, parts, ..
        } => {
            gather(&parts[0].generator, &at.compose(&parts[0].transform), visit)?;
            let cut = *operation == BooleanOperation::Difference;
            parts[1..].iter().try_for_each(|part| {
                visit(
                    &part.name,
                    &part.generator,
                    &at.compose(&part.transform),
                    cut,
                )
            })
        }
        Generator::Sculpted { source, .. } => gather(source, at, visit),
        _ => Ok(()),
    }
}

fn kind_of(
    generator: &Generator,
    at: &Transform,
    low: f64,
    k: f64,
    cut: bool,
) -> Result<AttachedKind, AppError> {
    let height = |p: [f64; 2]| (at.apply([p[0], p[1], 0.0])[1] - low) * k;
    Ok(match *generator {
        Generator::Sweep {
            ref path,
            width_mm,
            thickness_mm,
            end,
            ..
        } if !cut => {
            let start = [width_mm, thickness_mm];
            let mut ends = [path[0], path[path.len() - 1]].map(height);
            ends.sort_by(f64::total_cmp);
            AttachedKind::Handle {
                length_mm: geo::curve_length(path) * k,
                start_mm: start.map(|v| v * k),
                end_mm: end
                    .map_or(start, |e| [e.width_mm, e.thickness_mm])
                    .map(|v| v * k),
                at_mm: ends,
            }
        }
        Generator::Spout {
            ref path,
            base_mm,
            tip_mm,
            wall_mm,
            ..
        } if !cut => AttachedKind::Spout {
            length_mm: geo::curve_length(path) * k,
            base_mm: base_mm * k,
            tip_mm: tip_mm * k,
            wall_mm: wall_mm * k,
            at_mm: height(path[0]),
        },
        Generator::Feet {
            form, height_mm, ..
        } if !cut => match form {
            FeetForm::Ring { width_mm, .. } => AttachedKind::Ring {
                width_mm: width_mm * k,
                height_mm: height_mm * k,
            },
            FeetForm::Legs {
                shape,
                count,
                width_mm,
                tip_mm,
                thickness_mm,
            } => AttachedKind::Legs {
                shape,
                legs: count,
                width_mm: width_mm * k,
                tip_mm: tip_mm * k,
                thickness_mm: thickness_mm * k,
                height_mm: height_mm * k,
            },
        },
        Generator::Cylinder {
            diameter_mm,
            wall_mm: None,
            ..
        } if cut => AttachedKind::Hole {
            diameter_mm: diameter_mm * k,
        },
        _ => AttachedKind::Other {
            size: size_of(&build_mesh(generator)?, k),
            cut,
        },
    })
}

fn add(list: &mut Vec<Attached>, name: &str, kind: AttachedKind) {
    if let Some(old) = list.iter_mut().find(|old| old.kind.same(&kind)) {
        old.count += 1;
        return;
    }
    list.push(Attached {
        name: name.into(),
        count: 1,
        kind,
    });
}

impl AttachedKind {
    /// 종류를 가르는 번호와 치수들.
    fn values(&self) -> (u8, Vec<f64>) {
        match *self {
            Self::Handle {
                length_mm,
                start_mm: [a, b],
                end_mm: [c, d],
                at_mm: [e, f],
            } => (0, vec![length_mm, a, b, c, d, e, f]),
            Self::Spout {
                length_mm,
                base_mm,
                tip_mm,
                wall_mm,
                at_mm,
            } => (1, vec![length_mm, base_mm, tip_mm, wall_mm, at_mm]),
            Self::Ring {
                width_mm,
                height_mm,
            } => (2, vec![width_mm, height_mm]),
            Self::Legs {
                shape,
                width_mm,
                tip_mm,
                thickness_mm,
                height_mm,
                ..
            } => (
                3 + shape as u8,
                vec![width_mm, tip_mm, thickness_mm, height_mm],
            ),
            Self::Hole { diameter_mm } => (6, vec![diameter_mm]),
            Self::Other { ref size, cut } => {
                (7 + u8::from(cut), vec![size.width, size.height, size.depth])
            }
        }
    }

    /// 재거나 자르며 생기는 작은 차이는 같은 것으로 본다.
    fn same(&self, other: &Self) -> bool {
        const NEAR_MM: f64 = 0.1;
        let ((a, mine), (b, theirs)) = (self.values(), other.values());
        a == b
            && mine
                .iter()
                .zip(&theirs)
                .all(|(x, y)| (x - y).abs() < NEAR_MM)
    }
}

/// 유약마다 덮는 넓이(cm²). 초벌한 크기로 센다.
fn coat_areas(object: &SceneObject, clay: &Clay) -> Result<Vec<f64>, AppError> {
    if object.coats.is_empty() {
        return Ok(Vec::new());
    }
    let (mesh, areas) = build_glazed(&object.generator, &object.textures, object.touch.as_ref())?;
    let low = mesh.bounds().map_or(0.0, |(lo, _)| lo[1]);
    let bisque = 1.0 / (1.0 - clay.firing_rate);
    let covered = |coat: &Coat| -> f64 {
        mesh.indices
            .iter()
            .zip(&areas)
            .filter_map(|(t, area)| {
                let (from, to) = band(coat, *area)?;
                let corners = t.map(|v| mesh.positions[v as usize]);
                Some(area_between(corners, low + from, low + to))
            })
            .sum::<f64>()
            * bisque
            * bisque
            / 100.0
    };
    Ok(object.coats.iter().map(covered).collect())
}

/// 이 면에서 유약이 덮는 높이. 화면의 `glaze.ts`와 같은 규칙이다. 흘러내린 만큼은 새로 입히는 것이 아니라 세지 않는다.
fn band(coat: &Coat, area: Area) -> Option<(f64, f64)> {
    let from = if coat.from_mm > 0.0 {
        coat.from_mm
    } else {
        f64::NEG_INFINITY
    };
    let to = coat.to_mm.unwrap_or(f64::INFINITY);
    match area {
        Area::Contact => None,
        Area::Under => (coat.area != CoatArea::Inside && coat.underside)
            .then_some((f64::NEG_INFINITY, f64::INFINITY)),
        Area::Outside => (coat.area != CoatArea::Inside).then_some((from, to)),
        Area::Inside if coat.area == CoatArea::Outside => None,
        Area::Inside if coat.level_inside => Some((from, to)),
        Area::Inside => Some((f64::NEG_INFINITY, to)),
    }
}

/// 삼각형에서 두 높이 사이에 든 넓이.
fn area_between(corners: [[f64; 3]; 3], from: f64, to: f64) -> f64 {
    let mut shape = corners.to_vec();
    for (level, side) in [(from, 1.0), (to, -1.0)] {
        if !level.is_finite() {
            continue;
        }
        let far = |p: &[f64; 3]| (p[1] - level) * side;
        let mut kept = Vec::with_capacity(5);
        for i in 0..shape.len() {
            let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
            let (da, db) = (far(&a), far(&b));
            if da >= 0.0 {
                kept.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                kept.push([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t));
            }
        }
        shape = kept;
    }
    let mut sum = [0.0; 3];
    for w in shape.windows(2).skip(1) {
        let [u, v] = [0, 1].map(|n| [0, 1, 2].map(|i| w[n][i] - shape[0][i]));
        for (i, total) in sum.iter_mut().enumerate() {
            let (j, l) = ((i + 1) % 3, (i + 2) % 3);
            *total += u[j] * v[l] - u[l] * v[j];
        }
    }
    sum.iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0
}

/// 종이에 맞게 줄여 그린, 성형 치수를 적은 단면.
#[derive(Debug, Clone, PartialEq)]
pub struct SmallSection {
    pub drawing: Drawing,
    /// 1:`ratio`로 줄였다.
    pub ratio: f64,
    /// 왼쪽 절반이 겉모습인지. 아니면 전체를 자른 단면이다.
    pub halved: bool,
    /// 손잡이처럼 붙인 것을 빼고 그렸는지
    pub bare: bool,
}

/// `room` 안에 들어가는 가장 큰 축척으로 그린다. 자를 것이 없으면 `None`.
pub fn small_section(
    object: &SceneObject,
    clay: &Clay,
    room: [f64; 2],
) -> Result<Option<SmallSection>, AppError> {
    const RATIOS: [f64; 13] = [
        1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 15.0, 20.0, 50.0,
    ];
    let k = clay.forming_scale();
    let base = foundation(&object.generator);
    let halved = matches!(base, Generator::Wheel { .. });
    let mut bare = false;
    if halved {
        gather(
            &object.generator,
            &Transform::IDENTITY,
            &mut |_, _, _, cut| {
                bare |= !cut;
                Ok(())
            },
        )?;
    }
    let draw: Box<dyn Fn(f64) -> Drawing> = if halved {
        let wheel = section_of(base)?;
        Box::new(move |shown| section_drawing(&wheel, k, shown))
    } else {
        let Some(cut) = Cut::new(object)? else {
            return Ok(None);
        };
        Box::new(move |shown| cut.drawing(k, shown))
    };
    let fits = |drawing: &Drawing| {
        let size = drawing.bounds().1;
        size[0] <= room[0] && size[1] <= room[1]
    };
    Ok(RATIOS
        .into_iter()
        .map(|ratio| (ratio, draw(1.0 / ratio)))
        .find(|(_, drawing)| fits(drawing))
        .map(|(ratio, mut drawing)| {
            drawing.captions.clear();
            SmallSection {
                drawing,
                ratio,
                halved,
                bare,
            }
        }))
}

/// 붙인 손잡이나 물대 쪽으로 자른 단면.
struct Cut {
    rings: Vec<Vec<[f64; 2]>>,
    /// 붙인 것까지, 붙인 것을 뺀 몸통, 몸통 바닥의 `[왼쪽 끝, 오른쪽 끝]`
    whole: [f64; 2],
    body: [f64; 2],
    base: [f64; 2],
    low: f64,
    high: f64,
    /// 안쪽 바닥의 높이와 바닥 두께
    floor: Option<(f64, f64)>,
    walls: Vec<geo::WallSpot>,
}

fn reach(rings: &[Vec<[f64; 2]>], k: usize) -> [f64; 2] {
    let all = || rings.iter().flatten().map(|p| p[k]);
    [
        all().fold(f64::INFINITY, f64::min),
        all().fold(f64::NEG_INFINITY, f64::max),
    ]
}

impl Cut {
    fn new(object: &SceneObject) -> Result<Option<Self>, AppError> {
        let generator = &object.generator;
        let mut angle = None;
        gather(generator, &Transform::IDENTITY, &mut |_, part, at, cut| {
            if !cut && matches!(part, Generator::Sweep { .. } | Generator::Spout { .. }) {
                let [x, _, z] = at.position;
                angle = angle.or((x.hypot(z) > 1.0).then(|| z.atan2(x)));
            }
            Ok(())
        })?;
        let angle = angle.unwrap_or(0.0);
        let whole = build_surface(generator, &object.textures, object.touch.as_ref())?;
        let (pot, at) = body(generator);
        let pot = placed(build_mesh(pot)?, &at);
        // 원점에서 벗어난 몸통도 한가운데를 자른다.
        let centered = |mut mesh: TriangleMesh| {
            for p in &mut mesh.positions {
                p[0] -= at.position[0];
                p[2] -= at.position[2];
            }
            mesh
        };
        let (whole, pot) = (centered(whole), centered(pot));
        let rings = geo::cut_through(&whole, angle);
        let trunk = geo::cut_through(&pot, angle);
        if rings.is_empty() || trunk.is_empty() {
            return Ok(None);
        }
        // 자른 자리를 비켜난 다리나 울퉁불퉁한 입구까지 재어, 적어 둔 크기와 어긋나지 않게 한다.
        let [low, high] = whole.bounds().map_or([0.0; 2], |(lo, hi)| [lo[1], hi[1]]);
        let (s, c) = angle.sin_cos();
        let span = |mesh: &TriangleMesh, rings: &[Vec<[f64; 2]>]| {
            let cut = reach(rings, 0);
            let along = mesh.positions.iter().map(|p| p[0] * c + p[2] * s);
            let real = along.fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)]);
            let near = (0..2).all(|i| (real[i] - cut[i]).abs() < 0.01 * (cut[1] - cut[0]));
            if near {
                real
            } else {
                cut
            }
        };
        let (_, floor) = walls(foundation(generator))?;
        let hollow = !matches!(
            foundation(generator),
            Generator::Lid { .. } | Generator::Extrusion { .. }
        );
        let [bottom, top] = reach(&trunk, 1);
        let inside = bottom + floor.unwrap_or(0.0);
        let walls = [0.35, 0.65, 0.9]
            .into_iter()
            .filter(|_| hollow)
            .filter_map(|t| geo::wall_of(&pot, angle, inside + (top - inside) * t))
            .collect();
        let ground: Vec<Vec<_>> = trunk
            .iter()
            .map(|ring| {
                let on = |p: &&[f64; 2]| p[1] < bottom + 0.3;
                ring.iter().filter(on).copied().collect()
            })
            .collect();
        Ok(Some(Self {
            whole: span(&whole, &rings),
            body: span(&pot, &trunk),
            base: reach(&ground, 0),
            rings,
            low,
            high,
            floor: floor.map(|floor| (inside, floor)),
            walls,
        }))
    }

    fn drawing(&self, real: f64, shown: f64) -> Drawing {
        let k = real * shown;
        let place = |p: [f64; 2]| [p[0] * k, (self.low - p[1]) * k];
        let label = |name: &str, value: f64| format!("{name} {:.1}", value * real);
        let mut d = Drawing::default();
        let rings: Vec<Vec<_>> = self
            .rings
            .iter()
            .map(|ring| ring.iter().map(|&p| place(p)).collect())
            .collect();
        let shapes: Vec<_> = rings.iter().map(Vec::as_slice).collect();
        for line in geo::hatch_all(&shapes, 2.0) {
            d.path(Line::Thin, line);
        }
        for ring in rings {
            d.polygon(Line::Edge, ring);
        }

        let top = (self.low - self.high) * k;
        let across = |d: &mut Drawing, y: f64, [a, b]: [f64; 2], name: &str| {
            for x in [a, b] {
                d.path(Line::Thin, [[x * k, 0.0], [x * k, y + 1.0]]);
            }
            d.dimension([a * k, y], [b * k, y], Align::Middle, label(name, b - a));
        };
        let whole = self.whole;
        let mut y = 8.0;
        let wide = self.body[1] - self.body[0];
        for (range, name) in [(self.base, "바닥"), (self.body, "몸통"), (whole, "전체")] {
            let span = range[1] - range[0];
            // 거의 같은 폭을 두 번 적지 않는다.
            let known = match name {
                "바닥" => span > wide * 0.98,
                "전체" => span < wide + 0.5,
                _ => false,
            };
            if known {
                continue;
            }
            let alone = name == "몸통" && whole[1] - whole[0] < wide + 0.5;
            across(&mut d, y, range, if alone { "너비" } else { name });
            y += 7.0;
        }

        let x = whole[1] * k + 8.0;
        let drawn = reach(&self.rings, 1);
        for (y, missed) in [(0.0, drawn[0] - self.low), (top, self.high - drawn[1])] {
            // 자른 자리에 다리나 가장 높은 입구가 없으면 선을 기물 위까지 긋는다.
            let from = if missed > 0.5 { self.body[0] } else { whole[1] };
            d.path(Line::Thin, [[from * k + 1.0, y], [x + 1.0, y]]);
        }
        let height = label("높이", self.high - self.low);
        d.dimension([x, 0.0], [x, top], Align::Start, height);

        let mut below = f64::INFINITY;
        for wall in &self.walls {
            let [a, b] = [wall.inside, wall.outside].map(place);
            if below - a[1] < Drawing::TEXT_MM + 1.5 {
                continue;
            }
            below = a[1];
            d.path(Line::Thin, [[a[0] - 4.0, a[1]], a, b]);
            let text = label("벽", wall.thickness);
            d.text([a[0] - 4.5, a[1] + 1.0], Align::End, text);
        }
        // 바닥 두께는 왼쪽 안에, 글자가 들어갈 만큼 깊을 때만 적는다.
        if let (Some((level, floor)), false) = (self.floor, self.walls.is_empty()) {
            let at = place([self.body[0] * 0.6, level]);
            if at[1] - top > Drawing::TEXT_MM + 2.0 {
                d.text([at[0], at[1] - 1.5], Align::Start, label("바닥", floor));
            }
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramic_domain::{Layer, Part};
    use std::f64::consts::PI;

    fn clay() -> Clay {
        Clay::example()
    }

    fn cup() -> Generator {
        Generator::Cylinder {
            diameter_mm: 80.0,
            height_mm: 90.0,
            wall_mm: Some(4.0),
        }
    }

    fn handle() -> Generator {
        Generator::Sweep {
            path: vec![[38.0, 70.0], [68.0, 60.0], [68.0, 35.0], [38.0, 22.0]],
            width_mm: 14.0,
            thickness_mm: 8.0,
            end: None,
            section: Default::default(),
            flare_mm: 0.0,
        }
    }

    fn joined(others: Vec<Generator>, operation: BooleanOperation) -> Generator {
        let part = |(i, generator)| Part {
            name: format!("파트 {i}"),
            transform: Transform::IDENTITY,
            generator,
        };
        let parts = std::iter::once(cup()).chain(others);
        Generator::Boolean {
            operation,
            trim_inside: true,
            parts: parts.enumerate().map(part).collect(),
        }
    }

    fn object(generator: Generator, coats: Vec<Coat>) -> SceneObject {
        SceneObject {
            id: "a".into(),
            name: "컵".into(),
            transform: Transform::IDENTITY,
            generator,
            coats,
            firing: None,
            mold: None,
            textures: Vec::new(),
            touch: None,
        }
    }

    fn coat(area: CoatArea, from_mm: f64, to_mm: Option<f64>) -> Coat {
        Coat {
            glaze: serde_json::from_value(serde_json::json!({
                "name": "흰 유약", "color": "#ffffff", "gloss": 0.5, "opacity": 0.5,
                "breaking": 0.0, "speckle": 0.0, "crackle": 0.0,
            }))
            .unwrap(),
            area,
            from_mm,
            to_mm,
            drip_mm: 0.0,
            underside: false,
            level_inside: false,
            layer: Layer::default(),
        }
    }

    #[test]
    fn handle_is_measured_at_forming_size() {
        let clay = clay();
        let k = clay.forming_scale();
        let object = object(joined(vec![handle()], BooleanOperation::Union), Vec::new());
        let made = making(&object, &clay, SeamChoice::Miter).unwrap();
        assert_eq!(made.wall_mm, Some([4.0 * k, 4.0 * k]));
        // 몸통은 판으로 재단할 수 있다.
        assert_eq!(made.pieces.len(), 2);
        let [Attached { name, count, kind }] = &made.attached[..] else {
            panic!("{:?}", made.attached);
        };
        assert_eq!((name.as_str(), *count), ("파트 1", 1));
        let AttachedKind::Handle {
            length_mm,
            start_mm,
            at_mm,
            ..
        } = kind
        else {
            panic!("{kind:?}");
        };
        // 꺾은선보다 조금 길다.
        assert!((85.0 * k..105.0 * k).contains(length_mm), "{length_mm}");
        assert_eq!(*start_mm, [14.0 * k, 8.0 * k]);
        assert!((at_mm[0] - 22.0 * k).abs() < 1e-9 && (at_mm[1] - 70.0 * k).abs() < 1e-9);
    }

    #[test]
    fn repeated_holes_are_counted_once() {
        let hole = Generator::Cylinder {
            diameter_mm: 6.0,
            height_mm: 200.0,
            wall_mm: None,
        };
        let object = object(
            joined(vec![hole.clone(), hole], BooleanOperation::Difference),
            Vec::new(),
        );
        let made = making(&object, &clay(), SeamChoice::Miter).unwrap();
        assert_eq!(made.attached.len(), 1);
        assert_eq!(made.attached[0].count, 2);
        assert!(matches!(made.attached[0].kind, AttachedKind::Hole { .. }));
    }

    #[test]
    fn glazed_area_follows_the_reach_of_each_coat() {
        let clay = clay();
        let bisque = (1.0 / (1.0 - clay.firing_rate)).powi(2) / 100.0;
        let object = object(
            cup(),
            vec![
                coat(CoatArea::Outside, 10.0, Some(60.0)),
                coat(CoatArea::Inside, 10.0, None),
            ],
        );
        let made = making(&object, &clay, SeamChoice::Miter).unwrap();
        let outside = PI * 80.0 * 50.0 * bisque;
        // 안쪽은 아래 끝을 따로 켜지 않으면 바닥까지 입힌다.
        let inside = (PI * 72.0 * 86.0 + PI * 36.0 * 36.0) * bisque;
        for (found, real) in made.coat_cm2.iter().zip([outside, inside]) {
            assert!((found / real - 1.0).abs() < 0.03, "{found} {real}");
        }
    }

    fn texts(section: &SmallSection) -> Vec<String> {
        let text = |mark: &geo::Mark| match mark {
            geo::Mark::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        section.drawing.marks.iter().filter_map(text).collect()
    }

    #[test]
    fn section_shrinks_to_fit_but_keeps_real_sizes() {
        let clay = clay();
        let k = clay.forming_scale();
        let object = object(joined(vec![handle()], BooleanOperation::Union), Vec::new());
        let section = small_section(&object, &clay, [110.0, 80.0])
            .unwrap()
            .unwrap();
        let size = section.drawing.bounds().1;
        assert!(section.ratio > 1.0 && size[0] <= 110.0 && size[1] <= 80.0);
        let texts = texts(&section);
        for wanted in [
            format!("높이 {:.1}", 90.0 * k),
            format!("몸통 {:.1}", 80.0 * k),
            format!("벽 {:.1}", 4.0 * k),
            format!("바닥 {:.1}", 4.0 * k),
        ] {
            assert!(texts.contains(&wanted), "{wanted}: {texts:?}");
        }
        assert!(texts.iter().any(|t| t.starts_with("전체")));
    }

    #[test]
    fn height_counts_the_legs_beside_the_cut() {
        let feet = Generator::Feet {
            plan: None,
            form: FeetForm::Legs {
                shape: LegShape::Round,
                count: 3,
                width_mm: 12.0,
                tip_mm: 10.0,
                thickness_mm: 8.0,
            },
            height_mm: 20.0,
            inset_mm: 2.0,
            lean_deg: 0.0,
            flare_mm: 0.0,
            turn_deg: 40.0,
        };
        let clay = clay();
        let object = object(joined(vec![feet], BooleanOperation::Union), Vec::new());
        let section = small_section(&object, &clay, [110.0, 80.0])
            .unwrap()
            .unwrap();
        let height = making(&object, &clay, SeamChoice::Miter)
            .unwrap()
            .inspection
            .forming
            .height;
        assert!(
            (height - 110.0 * clay.forming_scale()).abs() < 0.1,
            "{height}"
        );
        let wanted = format!("높이 {height:.1}");
        assert!(texts(&section).contains(&wanted));
    }

    #[test]
    fn a_solid_shape_has_no_wall_to_label() {
        let slab = Generator::Extrusion {
            outline: vec![[0.0, 0.0], [90.0, 0.0], [90.0, 60.0], [0.0, 60.0]],
            thickness_mm: 6.0,
        };
        let section = small_section(&object(slab, Vec::new()), &clay(), [110.0, 80.0])
            .unwrap()
            .unwrap();
        assert!(!texts(&section).iter().any(|t| t.starts_with('벽')));
    }
}
