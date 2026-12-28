use crate::{block, boolean, positive, revolve, BooleanOp, GeometryError, TriangleMesh};
use std::f64::consts::PI;

/// 뚜껑을 끼울 입구의 안쪽 크기.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opening {
    /// 지름
    Round(f64),
    /// 너비와 깊이
    Rectangle(f64, f64),
}

/// 입구 위에 얹는 판과 안쪽으로 들어가는 턱, 꼭지로 된 뚜껑. 입구 높이가 y=0이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lid {
    pub opening: Opening,
    /// 입구 안쪽에서 판이 바깥으로 나가는 거리
    pub overhang: f64,
    /// 판과 턱의 두께
    pub thickness: f64,
    pub flange: f64,
    /// 턱과 입구 사이의 한쪽 틈
    pub clearance: f64,
    pub knob: Option<f64>,
}

impl Lid {
    pub fn mesh(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        positive(self.overhang, "걸치는 폭")?;
        positive(self.thickness, "뚜껑 두께")?;
        positive(self.flange, "턱 깊이")?;
        if !(self.clearance.is_finite() && self.clearance >= 0.0) {
            return Err(GeometryError::InvalidDimension("틈"));
        }
        let t = self.thickness;
        let narrow = match self.opening {
            Opening::Round(d) => d,
            Opening::Rectangle(w, d) => w.min(d),
        };
        let plate = narrow / 2.0 + self.overhang;
        if narrow / 2.0 - self.clearance - t <= 0.5 {
            return Err(GeometryError::InvalidProfile(
                "입구가 좁아 턱을 만들 수 없습니다. 두께나 틈을 줄여 주세요",
            ));
        }
        if self
            .knob
            .is_some_and(|k| !k.is_finite() || k <= 0.0 || k / 2.0 >= plate - t / 2.0)
        {
            return Err(GeometryError::InvalidDimension("꼭지 지름"));
        }
        match self.opening {
            Opening::Round(d) => {
                let outer = d / 2.0 - self.clearance;
                let soft = (t / 4.0).min(self.overhang / 2.0);
                let mut profile = vec![
                    [0.0, 0.0],
                    [outer - t, 0.0],
                    [outer - t, -self.flange],
                    [outer, -self.flange],
                    [outer, 0.0],
                    [plate, 0.0],
                    [plate, t - soft],
                    [plate - soft, t],
                ];
                match self.knob {
                    Some(knob) => profile.extend(knob_profile(knob, t)),
                    None => profile.push([0.0, t]),
                }
                revolve(&profile, radial)
            }
            Opening::Rectangle(w, d) => {
                let o = self.overhang;
                let mut lid = block(w + 2.0 * o, d + 2.0 * o, t)?;
                let c = self.clearance;
                let raised = |mut mesh: TriangleMesh, y: f64| {
                    mesh.positions.iter_mut().for_each(|p| p[1] += y);
                    mesh
                };
                // 턱의 윗부분을 판 속에 묻어 면끼리 겹치지 않게 한다.
                let frame = boolean(
                    &raised(
                        block(w - 2.0 * c, d - 2.0 * c, self.flange + t / 2.0)?,
                        -self.flange,
                    ),
                    &raised(
                        block(w - 2.0 * (c + t), d - 2.0 * (c + t), self.flange + 2.0 * t)?,
                        -self.flange - t / 2.0,
                    ),
                    BooleanOp::Difference,
                    false,
                )?;
                lid = boolean(&lid, &frame, BooleanOp::Union, false)?;
                if let Some(knob) = self.knob {
                    let mut profile = vec![[0.0, t / 2.0]];
                    let shape = knob_profile(knob, t);
                    profile.push([shape[0][0], t / 2.0]);
                    profile.extend(shape);
                    lid = boolean(&lid, &revolve(&profile, radial)?, BooleanOp::Union, false)?;
                }
                Ok(lid)
            }
        }
    }
}

/// 손가락이 걸리도록 목이 잘록한 꼭지. 높이 `y`에서 시작해 축 위에서 끝난다.
fn knob_profile(diameter: f64, y: f64) -> Vec<[f64; 2]> {
    const STEPS: usize = 16;
    let r = diameter / 2.0;
    let neck = 0.6 * r;
    let mut out = vec![[neck * 1.25, y], [neck, y + 0.25 * r]];
    // 머리는 납작한 타원
    let center = y + 0.95 * r;
    let start = (neck / r).asin();
    out.extend((0..STEPS).map(|i| {
        let a = PI - start - (PI - start) * i as f64 / STEPS as f64;
        [r * a.sin(), center + 0.55 * r * a.cos()]
    }));
    out.push([0.0, center + 0.55 * r]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lid(opening: Opening) -> Lid {
        Lid {
            opening,
            overhang: 4.0,
            thickness: 4.0,
            flange: 8.0,
            clearance: 1.0,
            knob: Some(22.0),
        }
    }

    #[test]
    fn lids_are_single_closed_solids() {
        for opening in [Opening::Round(72.0), Opening::Rectangle(80.0, 60.0)] {
            for knob in [None, Some(22.0)] {
                let lid = Lid {
                    knob,
                    ..lid(opening)
                };
                let mesh = lid.mesh(64).unwrap();
                assert_eq!(mesh.validate(), Ok(()), "{opening:?}");
                assert_eq!(mesh.shells().len(), 1);
                let (lo, hi) = mesh.bounds().unwrap();
                assert!((lo[1] + 8.0).abs() < 1e-9);
                assert!((hi[1] > 4.1) == knob.is_some());
            }
        }
    }

    #[test]
    fn impossible_lids_are_refused() {
        assert!(lid(Opening::Round(9.0)).mesh(64).is_err());
        let good = lid(Opening::Round(72.0));
        for bad in [
            Lid {
                clearance: -1.0,
                ..good
            },
            Lid {
                knob: Some(90.0),
                ..good
            },
            Lid {
                flange: 0.0,
                ..good
            },
        ] {
            assert!(bad.mesh(64).is_err());
        }
    }
}
