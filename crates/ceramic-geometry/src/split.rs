//! 프린터에 들어가지 않는 거푸집 조각을 세로로 나누고, 다시 맞물릴 더브테일을 낸다.
//!
//! 판은 석고가 닿는 면에 곧은 이음새만 남도록 밑면 쪽에서만 물린다. 틀은 바깥에 살을 덧대 위아래로
//! 밀어 끼운다. 어느 쪽도 받침 없이 출력된다.

use crate::form::{FormPiece, FLANGE_MM, WALL_MM};
use crate::mold::{moved, Mold, MoldOutside, MoldPart, OVERSHOOT_MM};
use crate::{block, boolean, extrude, tidy, BooleanOp, GeometryError, TriangleMesh};

/// 더브테일이 옆 조각으로 들어가는 길이
const TAB_MM: f64 = 8.0;
/// 뿌리에서 더브테일의 반폭
const NECK_MM: f64 = 5.0;
/// 끝으로 가며 한쪽에서 넓어지는 폭
const FLARE_MM: f64 = 1.5;
/// 더브테일과 홈 사이의 한쪽 틈
const LOOSE_MM: f64 = 0.2;
/// 판의 홈 천장이 처지는 만큼 비워 두는 높이
const HEADROOM_MM: f64 = 0.3;
/// 틀의 이음새에서 벽 바깥으로 덧대는 두께
pub(crate) const EAR_MM: f64 = 19.0;
/// 이음새 한쪽으로 덧대는 길이
pub(crate) const EAR_HALF_MM: f64 = 12.0;
/// 정렬 키와 이음새 사이에 남기는 거리
const CLEAR_MM: f64 = 3.0;
/// 이보다 좁은 조각은 만들지 않는다.
const NARROWEST_MM: f64 = 30.0;
const MOST: usize = 8;

/// 나누는 자리. 거푸집 가운데에서 잰다.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cuts {
    pub x: Vec<f64>,
    pub z: Vec<f64>,
}

/// 한 번에 출력할 조각
#[derive(Debug, Clone, PartialEq)]
pub struct FormPrint {
    /// 가운데가 원점이고 바닥이 y=0이다.
    pub mesh: TriangleMesh,
    /// 나누기 전 조각에서 이 조각의 가운데가 있던 `[x, z]`
    pub at: [f64; 2],
}

/// 폭이 `bed`를 넘지 않도록 고르게 나누되 `blocked`에 걸리면 가장 가까운 빈 자리로 옮긴다.
fn cuts(half: f64, bed: f64, blocked: &[[f64; 2]]) -> Result<Vec<f64>, GeometryError> {
    if 2.0 * half <= bed {
        return Ok(Vec::new());
    }
    let free = |c: f64| blocked.iter().all(|b| c <= b[0] || c >= b[1]);
    for n in 2..=MOST {
        let cell = 2.0 * half / n as f64;
        let places: Option<Vec<f64>> = (1..n)
            .map(|i| {
                let even = -half + cell * i as f64;
                (0..=(cell as i32))
                    .flat_map(|d| [even + d as f64, even - d as f64])
                    .find(|&c| free(c))
            })
            .collect();
        let Some(places) = places else { continue };
        let mut edges = vec![-half];
        edges.extend(&places);
        edges.push(half);
        let fits = edges.windows(2).enumerate().all(|(i, w)| {
            let tab = if i + 1 < n { TAB_MM } else { 0.0 };
            w[1] - w[0] >= NARROWEST_MM && w[1] - w[0] + tab <= bed
        });
        if fits {
            return Ok(places);
        }
    }
    Err(GeometryError::Unmoldable(
        "프린터 폭이 좁아 거푸집을 나눌 수 없습니다. 폭을 늘리거나 석고를 얇게 해 주세요",
    ))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Axis {
    X,
    Z,
}

/// 이음새 `cut`을 넘어 +쪽으로 내미는 더브테일. `along`은 이음새를 따라 잰 자리다.
#[derive(Debug, Clone, Copy)]
struct Tab {
    axis: Axis,
    cut: f64,
    along: f64,
}

impl Tab {
    /// y가 `from`에서 `to`까지인 기둥. `loose`만큼 사방으로 키운다.
    fn mesh(&self, loose: f64, from: f64, to: f64) -> Result<TriangleMesh, GeometryError> {
        let neck = NECK_MM + loose;
        let tip = neck + FLARE_MM;
        let end = self.cut + TAB_MM + loose;
        let root = self.cut - 1.0;
        let outline = [
            [root, -neck],
            [self.cut, -neck],
            [end, -tip],
            [end, tip],
            [self.cut, neck],
            [root, neck],
        ]
        .map(|[across, along]| match self.axis {
            Axis::X => [across, along + self.along],
            Axis::Z => [along + self.along, across],
        });
        Ok(moved(extrude(&outline, to - from)?, |[x, y, z]| {
            [x, y + from, z]
        }))
    }
}

/// 이음새를 따라 `[from, to]`에 놓는 더브테일의 자리
fn along(from: f64, to: f64) -> Vec<f64> {
    let length = to - from;
    if length < NARROWEST_MM {
        Vec::new()
    } else if length < 80.0 {
        vec![(from + to) / 2.0]
    } else {
        vec![from + length / 4.0, to - length / 4.0]
    }
}

fn cells(cuts: &[f64], far: f64) -> Vec<[f64; 2]> {
    let mut edges = vec![-far];
    edges.extend(cuts);
    edges.push(far);
    edges.windows(2).map(|w| [w[0], w[1]]).collect()
}

impl Mold {
    /// 조각을 가로세로 `bed` 안에 들어가게 나눈다. 이미 들어가면 그대로 하나다. 높이는 나누지 않는다.
    pub fn form_prints(&self, piece: FormPiece, bed: f64) -> Result<Vec<FormPrint>, GeometryError> {
        crate::positive(bed, "프린터 폭")?;
        let whole = self.form_mesh(piece)?;
        let (_, hi) = whole.bounds().ok_or(GeometryError::BooleanFailed)?;
        let cuts = self.form_cuts(piece, [hi[0], hi[2]], bed)?;
        if cuts == Cuts::default() {
            return Ok(vec![FormPrint {
                mesh: whole,
                at: [0.0, 0.0],
            }]);
        }
        let frame = !matches!(piece, FormPiece::Plate(_));
        let tabs = self.tabs(piece, &cuts, [hi[0], hi[2]]);
        let body = if frame {
            self.form_mesh_with(piece, &cuts)?
        } else {
            whole
        };
        let top = hi[1] + 2.0 * OVERSHOOT_MM;
        let tab_top = if frame { top } else { FLANGE_MM };
        let far = hi[0].max(hi[2]) + 2.0 * EAR_MM;

        let mut prints = Vec::new();
        for [z0, z1] in cells(&cuts.z, far) {
            for [x0, x1] in cells(&cuts.x, far) {
                let mut mask = moved(block(x1 - x0, z1 - z0, top + OVERSHOOT_MM)?, |[x, y, z]| {
                    [x + (x0 + x1) / 2.0, y - OVERSHOOT_MM, z + (z0 + z1) / 2.0]
                });
                for tab in &tabs {
                    let ([a, b], [c, d]) = match tab.axis {
                        Axis::X => ([x0, x1], [z0, z1]),
                        Axis::Z => ([z0, z1], [x0, x1]),
                    };
                    if tab.along < c || tab.along > d {
                        continue;
                    }
                    if tab.cut == b {
                        let tab = tab.mesh(0.0, -OVERSHOOT_MM - 1.0, tab_top)?;
                        mask = boolean(&mask, &tab, BooleanOp::Union, false)?;
                    } else if tab.cut == a {
                        let room = tab_top + HEADROOM_MM;
                        let slot = tab.mesh(LOOSE_MM, -OVERSHOOT_MM - 2.0, room)?;
                        mask = boolean(&mask, &slot, BooleanOp::Difference, false)?;
                    }
                }
                let part = boolean(&body, &mask, BooleanOp::Intersection, false)?;
                if part.indices.is_empty() {
                    continue;
                }
                // 틀을 셋 이상으로 나누면 가운데 칸에는 마주 보는 벽 두 개가 떨어져 남는다.
                for shell in tidy(&part)?.shells() {
                    let (lo, hi) = shell.bounds().ok_or(GeometryError::BooleanFailed)?;
                    let at = [(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0];
                    prints.push(FormPrint {
                        mesh: moved(shell, |[x, y, z]| [x - at[0], y, z - at[1]]),
                        at,
                    });
                }
            }
        }
        Ok(prints)
    }

    fn form_cuts(
        &self,
        piece: FormPiece,
        [x, z]: [f64; 2],
        bed: f64,
    ) -> Result<Cuts, GeometryError> {
        let (across, deep) = self.blocked(piece);
        // 한쪽을 나누면 이음새의 살이 다른 쪽으로 나온다.
        let ear = match piece {
            FormPiece::Plate(_) => 0.0,
            _ => EAR_MM - WALL_MM,
        };
        let wide = |other: &[f64]| if other.is_empty() { 0.0 } else { ear };
        let mut made = Cuts::default();
        for _ in 0..3 {
            made.x = cuts(x + wide(&made.z), bed, &across)?;
            made.z = cuts(z + wide(&made.x), bed, &deep)?;
        }
        Ok(made)
    }

    /// 이음새를 놓지 않을 x와 z의 범위
    fn blocked(&self, piece: FormPiece) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
        let around = |c: f64, r: f64| [c - r - CLEAR_MM, c + r + CLEAR_MM];
        match piece {
            FormPiece::Plate(MoldPart::Base) => (
                self.base_keys.iter().map(|k| around(k[0], k[1])).collect(),
                self.base_keys.iter().map(|k| around(0.0, k[1])).collect(),
            ),
            FormPiece::Plate(part) => {
                let side = if part == MoldPart::Front { 1.0 } else { -1.0 };
                let middle = self.height - self.side_length() / 2.0;
                let r = self.key_radius;
                let base = self.base_keys.iter().map(|k| around(k[0], k[1]));
                (
                    self.keys
                        .iter()
                        .map(|k| around(k[0], r))
                        .chain(base)
                        .collect(),
                    self.keys
                        .iter()
                        .map(|k| around(side * (middle - k[1]), r))
                        .collect(),
                )
            }
            // 둥근 틀은 붓는 틈 안에서 나눠야 둥근 벽이 길게 갈라지지 않는다.
            FormPiece::SideFrame if self.outside == MoldOutside::Round => {
                let slot = self.slot_half() - EAR_HALF_MM;
                let far = f64::INFINITY;
                (vec![[-far, -slot], [slot, far]], Vec::new())
            }
            _ => (Vec::new(), Vec::new()),
        }
    }

    fn tabs(&self, piece: FormPiece, cuts: &Cuts, [x, z]: [f64; 2]) -> Vec<Tab> {
        let axes = [
            (Axis::X, &cuts.x, &cuts.z, z),
            (Axis::Z, &cuts.z, &cuts.x, x),
        ];
        let mut tabs = Vec::new();
        for (axis, here, there, reach) in axes {
            for &cut in here {
                let places = match piece {
                    FormPiece::Plate(part) => {
                        let round = part == MoldPart::Base && self.outside == MoldOutside::Round;
                        // 둥근 판에서는 더브테일 끝까지 판 안에 있어야 한다.
                        let edge = if round {
                            let tip = cut.abs() + TAB_MM;
                            (reach * reach - tip * tip).max(0.0).sqrt()
                        } else {
                            reach
                        };
                        cells(there, reach)
                            .into_iter()
                            .flat_map(|[a, b]| along(a.max(-edge), b.min(edge)))
                            .collect()
                    }
                    _ => {
                        let ear = reach + (EAR_MM - WALL_MM) / 2.0;
                        vec![-ear, ear]
                    }
                };
                tabs.extend(places.into_iter().map(|along| Tab { axis, cut, along }));
            }
        }
        tabs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mold, Master, MoldSpec, Recess};

    fn molds() -> Vec<Mold> {
        let dish = Master {
            contour: vec![[62.0, 0.0], [62.0, 5.0], [85.0, 8.0], [111.0, 28.0]],
            height: 30.0,
            recess: Some(Recess {
                radius: 56.0,
                depth: 5.0,
                edge: 1.0,
            }),
        };
        let vase = Master {
            contour: vec![[36.0, 0.0], [60.0, 85.0], [25.0, 170.0], [33.0, 200.0]],
            height: 200.0,
            recess: None,
        };
        let mut out = Vec::new();
        for master in [dish, vase] {
            for outside in [MoldOutside::Block, MoldOutside::Round] {
                let spec = MoldSpec {
                    outside,
                    plaster: 30.0,
                    key: 14.0,
                    spare: 20.0,
                    spare_angle: 10.0,
                    base: true,
                    draft: 3.0,
                };
                out.push(mold(&master, &spec, 1.13).unwrap());
            }
        }
        out
    }

    #[test]
    fn every_print_fits_and_together_make_the_whole_piece() {
        for made in molds() {
            for piece in made.form_pieces() {
                for bed in [130.0, 220.0] {
                    let what = format!("{piece:?} {bed} {:?}", made.outside);
                    let whole = made.form_mesh(piece).unwrap();
                    let (_, hi) = whole.bounds().unwrap();
                    let prints = made.form_prints(piece, bed).unwrap();
                    assert_eq!(
                        prints.len() == 1,
                        hi[0].max(hi[2]) * 2.0 <= bed,
                        "{what} {hi:?}"
                    );
                    let mut total = 0.0;
                    for print in &prints {
                        print.mesh.validate().unwrap();
                        assert_eq!(print.mesh.shells().len(), 1, "{what}");
                        let (lo, hi) = print.mesh.bounds().unwrap();
                        assert!(lo[1].abs() < 1e-5, "{what} {lo:?}");
                        assert!(
                            hi[0] - lo[0] <= bed + 1e-6 && hi[2] - lo[2] <= bed + 1e-6,
                            "{what}"
                        );
                        total += print.mesh.volume();
                    }
                    if prints.len() == 1 {
                        continue;
                    }
                    // 겹치면 합이 늘고 빠진 데가 있으면 줄므로, 더브테일의 틈만큼만 모자라야 한다.
                    let reach = [hi[0], hi[2]];
                    let cuts = made.form_cuts(piece, reach, bed).unwrap();
                    let joints = made.tabs(piece, &cuts, reach).len() as f64;
                    let area = |loose: f64| (2.0 * (NECK_MM + loose) + FLARE_MM) * (TAB_MM + loose);
                    let gap = match piece {
                        FormPiece::Plate(_) => {
                            area(LOOSE_MM) * (FLANGE_MM + HEADROOM_MM) - area(0.0) * FLANGE_MM
                        }
                        _ => (area(LOOSE_MM) - area(0.0)) * hi[1],
                    };
                    let body = made.form_mesh_with(piece, &cuts).unwrap().volume();
                    let lost = body - total;
                    assert!(
                        joints > 0.0 && (lost - joints * gap).abs() < 0.01,
                        "{what} {lost}"
                    );
                }
            }
        }
    }

    #[test]
    fn joints_stay_clear_of_the_alignment_keys() {
        for made in molds() {
            for piece in made.form_pieces() {
                let whole = made.form_mesh(piece).unwrap();
                let (_, hi) = whole.bounds().unwrap();
                let cuts = made.form_cuts(piece, [hi[0], hi[2]], 220.0).unwrap();
                let (x, z) = made.blocked(piece);
                for (cuts, blocked) in [(cuts.x, x), (cuts.z, z)] {
                    for c in cuts {
                        assert!(blocked.iter().all(|b| c <= b[0] || c >= b[1]));
                    }
                }
            }
        }
    }

    #[test]
    fn split_frames_still_drop_over_the_plates() {
        for made in molds() {
            for (part, frame) in [
                (MoldPart::Front, FormPiece::SideFrame),
                (MoldPart::Back, FormPiece::SideFrame),
                (MoldPart::Base, FormPiece::BaseFrame),
            ] {
                let plate = made.form_mesh(FormPiece::Plate(part)).unwrap();
                for print in made.form_prints(frame, 220.0).unwrap() {
                    let [x, z] = print.at;
                    let mesh = moved(print.mesh, |p| {
                        [p[0] + x, p[1] + FLANGE_MM + 0.05, p[2] + z]
                    });
                    let both = boolean(&plate, &mesh, BooleanOp::Union, false).unwrap();
                    let apart = plate.volume() + mesh.volume();
                    assert!((both.volume() - apart).abs() < 1e-3, "{part:?}");
                }
            }
        }
    }

    #[test]
    fn refuses_a_printer_that_is_far_too_small() {
        assert!(molds()[0].form_prints(FormPiece::SideFrame, 40.0).is_err());
    }
}
