//! 석고 파트를 부어 만드는 거푸집. 원형이 솟은 판을 바닥에 두고 둘레에 틀을 끼운 뒤 석고를 붓는다.
//!
//! 굳은 뒤 틀을 위로 들어내고 석고를 판에서 떼어 낸다. 형상은 모두 붓는 방향이 +Y다.

use crate::mold::{cap, moved, turned_up, Mold, MoldOutside, MoldPart, MOLD_RADIAL, OVERSHOOT_MM};
use crate::split::{Cuts, EAR_HALF_MM, EAR_MM};
use crate::{
    block, boolean, cylinder, extrude, revolve, tidy, BooleanOp, GeometryError, TriangleMesh,
};
use std::f64::consts::PI;

/// 틀의 벽 두께
pub(crate) const WALL_MM: f64 = 3.0;
/// 틀을 받치는 판 가장자리의 두께
pub(crate) const FLANGE_MM: f64 = 4.0;
/// 틀이 끼워지는 턱의 최소 높이
const STEP_MM: f64 = 5.0;
/// 판에서 가장 깊이 파인 곳 아래에 남기는 두께
const UNDER_MM: f64 = 2.0;
/// 틀과 판 사이의 한쪽 틈
const PLAY_MM: f64 = 0.2;
/// 원통 몰드의 틀에서 석고를 붓는 틈의 폭. 바깥지름에 대한 비율이다.
const SLOT: f64 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormPiece {
    /// 이 파트의 분할면을 만드는 판
    Plate(MoldPart),
    /// 앞쪽과 뒤쪽 파트에 함께 쓰는 틀
    SideFrame,
    BaseFrame,
}

impl Mold {
    pub fn form_pieces(&self) -> Vec<FormPiece> {
        let mut pieces = vec![
            FormPiece::Plate(MoldPart::Front),
            FormPiece::Plate(MoldPart::Back),
            FormPiece::SideFrame,
        ];
        if self.has_base {
            pieces.extend([FormPiece::Plate(MoldPart::Base), FormPiece::BaseFrame]);
        }
        pieces
    }

    /// 바닥면이 y=0이고 가운데가 원점인 거푸집 조각
    pub fn form_mesh(&self, piece: FormPiece) -> Result<TriangleMesh, GeometryError> {
        self.form_mesh_with(piece, &Cuts::default())
    }

    /// 나눌 자리마다 바깥에 이음새의 살을 덧댄 조각. 판에는 살이 필요 없다.
    pub(crate) fn form_mesh_with(
        &self,
        piece: FormPiece,
        cuts: &Cuts,
    ) -> Result<TriangleMesh, GeometryError> {
        let (mesh, foot) = match piece {
            FormPiece::Plate(part) => {
                let step = self.step(part == MoldPart::Base);
                (self.plate(part)?, step + FLANGE_MM)
            }
            FormPiece::SideFrame => (self.side_frame(cuts)?, self.step(false)),
            FormPiece::BaseFrame => (self.base_frame(cuts)?, self.step(true)),
        };
        tidy(&moved(mesh, |[x, y, z]| [x, y + foot, z]))
    }

    /// 원통 몰드의 앞뒤 파트는 틀의 틈 높이까지만 부으므로 등이 평평해진다. 그 높이를 돌려준다.
    pub fn fill_height(&self, part: MoldPart) -> f64 {
        match (part, self.outside) {
            (MoldPart::Base, _) => self.floor,
            (_, MoldOutside::Block) => self.half_width,
            (_, MoldOutside::Round) => self.half_width * (1.0 - SLOT * SLOT).sqrt(),
        }
    }

    /// 원통 몰드의 틀에서 석고를 붓는 틈의 반폭
    pub(crate) fn slot_half(&self) -> f64 {
        self.half_width * SLOT
    }

    /// 앞뒤 파트의 높이
    pub(crate) fn side_length(&self) -> f64 {
        self.height - if self.has_base { self.floor } else { 0.0 }
    }

    /// 틀이 끼워지는 턱의 높이. 파인 자국보다 두꺼워야 한다.
    fn step(&self, base: bool) -> f64 {
        let deepest = if base {
            let plug = self.plug.last().map_or(0.0, |p| p[1] - self.floor);
            plug.max(self.key_rise())
        } else {
            self.key_rise()
        };
        STEP_MM.max(deepest + UNDER_MM)
    }

    /// 붓는 면이 y=0인 판
    fn plate(&self, part: MoldPart) -> Result<TriangleMesh, GeometryError> {
        let base = part == MoldPart::Base;
        let step = self.step(base);
        let w = self.half_width;
        let brim = w + PLAY_MM + WALL_MM;
        let bottom = -step - FLANGE_MM;
        // 두 판이 맞닿는 면이 남지 않게 턱은 판 속에서 시작한다.
        let (flange, raised) = if base && self.outside == MoldOutside::Round {
            (
                cylinder(brim, FLANGE_MM, MOLD_RADIAL, 1)?,
                cylinder(w, step + FLANGE_MM / 2.0, MOLD_RADIAL, 1)?,
            )
        } else {
            let length = if base { 2.0 * w } else { self.side_length() };
            (
                block(2.0 * brim, length + 2.0 * (brim - w), FLANGE_MM)?,
                block(2.0 * w, length, step + FLANGE_MM / 2.0)?,
            )
        };
        let lift = |mesh, by: f64| moved(mesh, move |[x, y, z]| [x, y + by, z]);
        let mut plate = boolean(
            &lift(flange, bottom),
            &lift(raised, bottom + FLANGE_MM / 2.0),
            BooleanOp::Union,
            false,
        )?;

        if base {
            let down = |[x, y, z]: [f64; 3]| [x, self.floor - y, -z];
            if let Some(plug) = self.plug_mesh()? {
                plate = boolean(&plate, &moved(plug, down), BooleanOp::Difference, false)?;
            }
            for &[x, radius] in &self.base_keys {
                let key = moved(cap(radius, 0.0, 1.0)?, |[a, b, c]| [a + x, -b, -c]);
                plate = boolean(&plate, &key, BooleanOp::Difference, false)?;
            }
            return Ok(plate);
        }

        let side = if part == MoldPart::Front { 1.0 } else { -1.0 };
        let middle = self.height - self.side_length() / 2.0;
        // 몰드의 z를 위로 세운다.
        let stand = |[x, y, z]: [f64; 3]| [x, side * z, side * (middle - y)];
        let mut vessel = revolve(&self.hollow(0.0), MOLD_RADIAL)?;
        for &[x, radius] in &self.base_keys {
            let key = moved(cap(radius, self.clearance(), 0.0)?, |[a, b, c]| {
                [a + x, b + self.floor, c]
            });
            vessel = boolean(&vessel, &key, BooleanOp::Union, false)?;
        }
        // 판 속에 묻히는 만큼만 남기고 반대쪽 반을 버린다.
        let far = 2.0 * w + 2.0 * OVERSHOOT_MM;
        let other = moved(
            block(far, 2.0 * self.height, w + OVERSHOOT_MM)?,
            |[x, y, z]| [x, y - step / 2.0 - w - OVERSHOOT_MM, z],
        );
        let vessel = boolean(&moved(vessel, stand), &other, BooleanOp::Difference, false)?;
        plate = boolean(&plate, &vessel, BooleanOp::Union, false)?;

        // 앞쪽 석고에 솟는 키는 판에 파고, 뒤쪽 석고에 파이는 자리는 판에 세운다.
        let (clearance, op) = if side > 0.0 {
            (0.0, BooleanOp::Difference)
        } else {
            (self.clearance(), BooleanOp::Union)
        };
        for &[x, y] in &self.keys {
            let key = moved(cap(self.key_radius, clearance, 1.0)?, |p| {
                let [a, b, c] = turned_up(p);
                stand([a + x, b + y, c])
            });
            plate = boolean(&plate, &key, op, false)?;
        }
        Ok(plate)
    }

    /// 틀의 바깥 덩어리에 이음새의 살을 더한다. `half`는 틀 안쪽 면까지의 거리다.
    fn with_ears(
        &self,
        mut outer: TriangleMesh,
        half: [f64; 2],
        cuts: &Cuts,
        [bottom, height]: [f64; 2],
    ) -> Result<TriangleMesh, GeometryError> {
        let [x, z] = half.map(|h| 2.0 * (h + EAR_MM));
        let across = cuts.x.iter().map(|&c| (2.0 * EAR_HALF_MM, z, [c, 0.0]));
        let deep = cuts.z.iter().map(|&c| (x, 2.0 * EAR_HALF_MM, [0.0, c]));
        for (width, depth, at) in across.chain(deep) {
            let ear = moved(block(width, depth, height)?, |[x, y, z]| {
                [x + at[0], y + bottom, z + at[1]]
            });
            outer = boolean(&outer, &ear, BooleanOp::Union, false)?;
        }
        Ok(outer)
    }

    fn side_frame(&self, cuts: &Cuts) -> Result<TriangleMesh, GeometryError> {
        let step = self.step(false);
        let fill = self.fill_height(MoldPart::Front);
        let length = self.side_length() + 2.0 * PLAY_MM;
        // 아래는 턱을 감싸는 곧은 벽, 위는 몰드의 바깥 모양
        let shell = |grow: f64, below: f64, length: f64, above: f64| {
            let r = self.half_width + PLAY_MM + grow;
            match self.outside {
                MoldOutside::Block => Ok(moved(
                    block(2.0 * r, length, below + fill + above)?,
                    |[x, y, z]| [x, y - below, z],
                )),
                MoldOutside::Round => {
                    let steps = MOLD_RADIAL as usize / 2;
                    let mut outline = vec![[-r, -below], [r, -below]];
                    outline.extend((0..=steps).map(|i| {
                        let (s, c) = (PI * i as f64 / steps as f64).sin_cos();
                        [r * c, if i == steps { 0.0 } else { r * s }]
                    }));
                    Ok(moved(extrude(&outline, length)?, |[x, y, z]| {
                        [x, z, length / 2.0 - y]
                    }))
                }
            }
        };
        let outer = shell(WALL_MM, step, length + 2.0 * WALL_MM, 0.0)?;
        let half = [self.half_width + PLAY_MM, length / 2.0];
        let outer = self.with_ears(outer, half, cuts, [-step, step + fill])?;
        let inner = shell(0.0, step + OVERSHOOT_MM, length, OVERSHOOT_MM)?;
        let frame = boolean(&outer, &inner, BooleanOp::Difference, false)?;
        if self.outside == MoldOutside::Block {
            return Ok(frame);
        }
        // 둥근 틀은 위를 잘라 붓는 틈을 낸다.
        let above = moved(
            block(
                4.0 * self.half_width,
                2.0 * length,
                self.half_width + OVERSHOOT_MM,
            )?,
            |[x, y, z]| [x, y + fill, z],
        );
        boolean(&frame, &above, BooleanOp::Difference, false)
    }

    fn base_frame(&self, cuts: &Cuts) -> Result<TriangleMesh, GeometryError> {
        let step = self.step(true);
        let tube = |grow: f64, below: f64, height: f64| {
            let r = self.half_width + PLAY_MM + grow;
            let made = match self.outside {
                MoldOutside::Block => block(2.0 * r, 2.0 * r, height),
                MoldOutside::Round => cylinder(r, height, MOLD_RADIAL, 1),
            };
            Ok::<_, GeometryError>(moved(made?, |[x, y, z]| [x, y - below, z]))
        };
        let height = step + self.floor;
        let half = [self.half_width + PLAY_MM; 2];
        let outer = self.with_ears(tube(WALL_MM, step, height)?, half, cuts, [-step, height])?;
        boolean(
            &outer,
            &tube(0.0, step + OVERSHOOT_MM, height + 2.0 * OVERSHOOT_MM)?,
            BooleanOp::Difference,
            false,
        )
    }

    /// 판 위에 석고를 부으면 몰드 파트와 같은 모양이 나오는지 본다.
    pub fn plate_matches(&self, part: MoldPart) -> Result<bool, GeometryError> {
        // 바깥면은 틀이 정하므로 사각으로 놓고 안쪽만 견준다.
        let square = Mold {
            outside: MoldOutside::Block,
            ..self.clone()
        };
        let base = part == MoldPart::Base;
        let step = square.step(base);
        let (length, fill) = if base {
            (2.0 * self.half_width, self.floor)
        } else {
            (self.side_length(), self.half_width)
        };
        let space = moved(
            block(2.0 * self.half_width, length, step + fill)?,
            |[x, y, z]| [x, y - step, z],
        );
        let poured = boolean(&space, &square.plate(part)?, BooleanOp::Difference, false)?;
        let wanted = square.mesh(part)?.volume();
        Ok((tidy(&poured)?.volume() - wanted).abs() < wanted * 1e-5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mold, Master, MoldSpec, Probe, Recess};

    fn molds() -> Vec<Mold> {
        let footed = Master {
            contour: vec![
                [24.0, 0.0],
                [25.0, 1.0],
                [25.0, 5.0],
                [32.0, 5.0],
                [44.0, 40.0],
                [36.0, 90.0],
            ],
            height: 90.0,
            recess: Some(Recess {
                radius: 20.0,
                depth: 5.0,
                edge: 1.0,
            }),
        };
        let flat = Master {
            contour: vec![[30.0, 0.0], [45.0, 40.0], [35.0, 90.0]],
            height: 90.0,
            recess: None,
        };
        let mut out = Vec::new();
        for master in [flat, footed] {
            for outside in [MoldOutside::Block, MoldOutside::Round] {
                for (base, spare) in [(false, 20.0), (true, 0.0)] {
                    let spec = MoldSpec {
                        outside,
                        plaster: 30.0,
                        key: 14.0,
                        spare,
                        spare_angle: 10.0,
                        base,
                        draft: 3.0,
                    };
                    out.push(mold(&master, &spec, 1.13).unwrap());
                }
            }
        }
        out
    }

    #[test]
    fn plaster_poured_on_a_plate_is_the_mold_part() {
        for made in molds() {
            for part in made.parts() {
                assert!(made.plate_matches(part).unwrap(), "{part:?} {made:?}");
            }
        }
    }

    #[test]
    fn pieces_are_closed_solids_standing_on_the_ground() {
        for made in molds() {
            let pieces = made.form_pieces();
            assert_eq!(pieces.len(), if made.has_base { 5 } else { 3 });
            for piece in pieces {
                let mesh = made.form_mesh(piece).unwrap();
                mesh.validate().unwrap();
                assert_eq!(mesh.shells().len(), 1, "{piece:?}");
                let (lo, hi) = mesh.bounds().unwrap();
                assert!(lo[1].abs() < 1e-6, "{piece:?} {lo:?}");
                assert!((lo[0] + hi[0]).abs() < 1e-6 && (lo[2] + hi[2]).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn frames_drop_over_the_plates_without_touching() {
        for made in molds() {
            let base = made
                .has_base
                .then_some((MoldPart::Base, FormPiece::BaseFrame));
            let sides = [
                (MoldPart::Front, FormPiece::SideFrame),
                (MoldPart::Back, FormPiece::SideFrame),
            ];
            for (part, frame) in sides.into_iter().chain(base) {
                let plate = made.form_mesh(FormPiece::Plate(part)).unwrap();
                // 끝까지 내려가면 판 가장자리에 닿으므로 살짝 띄운 자리와 반쯤 들어낸 자리를 본다.
                for lift in [0.05, 40.0] {
                    let frame = moved(made.form_mesh(frame).unwrap(), |[x, y, z]| {
                        [x, y + FLANGE_MM + lift, z]
                    });
                    let both = boolean(&plate, &frame, BooleanOp::Union, false).unwrap();
                    let apart = plate.volume() + frame.volume();
                    assert!((both.volume() - apart).abs() < 1e-3, "{part:?} {lift}");
                }
            }
        }
    }

    #[test]
    fn plaster_lifts_off_every_plate() {
        // 위에서 내려다본 광선이 판을 한 번만 지나면 위로 빠지는 데 걸리는 곳이 없다.
        for made in molds() {
            for part in made.parts() {
                let plate = made.form_mesh(FormPiece::Plate(part)).unwrap();
                let (lo, hi) = plate.bounds().unwrap();
                let probe = Probe::new(&plate);
                for i in 0..50 {
                    for j in 0..50 {
                        let x = lo[0] + (hi[0] - lo[0]) * (i as f64 + 0.513) / 50.0;
                        let z = lo[2] + (hi[2] - lo[2]) * (j as f64 + 0.487) / 50.0;
                        let mut y = hi[1] + 1.0;
                        let mut hits = 0;
                        while let Some((d, _)) = probe.first([x, y, z], [0.0, -1.0, 0.0]) {
                            y -= d + 1e-4;
                            hits += 1;
                        }
                        assert!(hits == 2 || hits == 0, "{part:?} {x} {z}: {hits}");
                    }
                }
            }
        }
    }
}
