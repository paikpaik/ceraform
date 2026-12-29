//! 회전체 기물을 흙물로 떠내는 석고 몰드. 회전축을 지나는 z=0 평면에서 앞뒤로 나눈다.

use crate::polygon::is_simple;
use crate::{
    boolean, cylinder, extrude, positive, revolve, tidy, BooleanOp, GeometryError, TriangleMesh,
};
use std::f64::consts::{PI, TAU};

type P = [f64; 2];

/// 캐비티의 분할 수. 화면의 기물과 같아야 면이 정확히 겹친다.
pub const MOLD_RADIAL: u32 = 128;
const RADIAL: u32 = MOLD_RADIAL;
/// 키와 석고 가장자리 사이에 남기는 살
const KEY_MARGIN_MM: f64 = 4.0;
/// 키가 솟은 높이를 밑면 반지름으로 나눈 값. 반구보다 낮아야 걸리지 않고 빠진다.
const KEY_RISE: f64 = 0.6;
/// 바닥 파트의 두 키 가운데 작은 쪽의 크기 비율
const SMALL_KEY: f64 = 0.7;
/// 맞물리는 구멍을 키보다 크게 파는 폭
const KEY_CLEARANCE_MM: f64 = 0.3;
/// 빼는 도형이 면과 겹치지 않게 석고 밖으로 내미는 길이
pub(crate) const OVERSHOOT_MM: f64 = 5.0;

/// 몰드로 뜰 겉모양. 입술은 떼어 낸 뒤 다듬으므로 둥글리기 전의 모양이다.
#[derive(Debug, Clone, PartialEq)]
pub struct Master {
    /// 바닥에 닿는 곳에서 입구까지의 겉면 `[반지름, 높이]`. 첫 점의 높이는 0이다.
    pub contour: Vec<P>,
    /// 입구를 잘라 낼 높이
    pub height: f64,
    pub recess: Option<Recess>,
}

/// 굽 안쪽의 파인 곳.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recess {
    pub radius: f64,
    pub depth: f64,
    /// 바닥에 닿는 모서리를 접은 크기
    pub edge: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoldOutside {
    Block,
    Round,
}

/// 몰드의 실제 치수(mm). 수축 보정을 하지 않는다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoldSpec {
    pub outside: MoldOutside,
    /// 캐비티의 가장 넓은 곳과 바닥에서 남기는 석고 두께
    pub plaster: f64,
    /// 정렬 키의 밑면 지름
    pub key: f64,
    /// 입구 위 스페어의 높이. 0이면 만들지 않는다.
    pub spare: f64,
    /// 스페어가 벌어지는 각도(도)
    pub spare_angle: f64,
    /// 바닥이 평평해도 바닥 파트를 따로 만든다. 굽이 파였으면 언제나 따로 만든다.
    pub base: bool,
    /// 굽 안쪽 석고가 빠지도록 기울이는 각도(도)
    pub draft: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoldPart {
    /// z가 0보다 큰 쪽
    Front,
    Back,
    Base,
}

/// 치수를 모두 정한 몰드. 형상은 `mesh`로 만든다.
#[derive(Debug, Clone, PartialEq)]
pub struct Mold {
    /// 스페어까지 채운 공간의 단면. 축에서 시작해 축에서 끝난다.
    pub cavity: Vec<P>,
    /// 몰드 바깥면까지의 거리
    pub half_width: f64,
    /// 몰드 전체 높이
    pub height: f64,
    /// 기물의 바닥이 놓이는 높이
    pub floor: f64,
    /// 입구를 잘라 낼 높이
    pub trim: f64,
    pub has_base: bool,
    /// 분할면에 놓는 키의 `[축에서의 거리, 높이]`
    pub keys: Vec<P>,
    /// 바닥 파트 윗면에 솟은 키의 `[x, 밑면 반지름]`. 거푸집에서 빠지도록 앞뒤가 만나는 선에 놓는다.
    pub base_keys: Vec<P>,
    pub(crate) outside: MoldOutside,
    pub(crate) key_radius: f64,
    pub(crate) contour: Vec<P>,
    pub(crate) plug: Vec<P>,
}

fn invalid<T>(message: &'static str) -> Result<T, GeometryError> {
    Err(GeometryError::Unmoldable(message))
}

/// `from`에서 `to` 높이 사이에서 가장 넓은 곳의 반지름
fn widest(contour: &[P], from: f64, to: f64) -> f64 {
    contour
        .windows(2)
        .filter(|w| w[0][1].max(w[1][1]) >= from && w[0][1].min(w[1][1]) <= to)
        .flat_map(|w| {
            let at = |y: f64| {
                let rise = w[1][1] - w[0][1];
                if rise.abs() < 1e-9 {
                    return w[0][0].max(w[1][0]);
                }
                let t = ((y - w[0][1]) / rise).clamp(0.0, 1.0);
                w[0][0] + t * (w[1][0] - w[0][0])
            };
            [at(from), at(to)]
        })
        .fold(0.0, f64::max)
}

/// `scale`은 완성 크기를 성형 크기로 바꾸는 배율이다. 기물에만 곱한다.
pub fn mold(master: &Master, spec: &MoldSpec, scale: f64) -> Result<Mold, GeometryError> {
    positive(scale, "수축률")?;
    positive(spec.plaster, "석고 두께")?;
    positive(spec.key, "정렬 키")?;
    if !(spec.spare.is_finite() && spec.spare >= 0.0) {
        return Err(GeometryError::InvalidDimension("스페어 높이"));
    }
    if !(0.0..=45.0).contains(&spec.spare_angle) || !(0.0..=15.0).contains(&spec.draft) {
        return Err(GeometryError::InvalidDimension("각도"));
    }
    if spec.plaster < spec.key + 2.0 * KEY_MARGIN_MM {
        return invalid(
            "석고가 얇아 정렬 키를 놓을 자리가 없습니다. 석고를 두껍게 하거나 키를 줄여 주세요",
        );
    }
    if master.contour.len() < 2 {
        return invalid("겉면에 점이 2개 이상 필요합니다");
    }

    let floor = spec.plaster;
    let place = |p: P| [p[0] * scale, p[1] * scale + floor];
    let mut contour: Vec<P> = master.contour.iter().copied().map(place).collect();
    let top_of = |line: &[P]| line.iter().fold(f64::MIN, |y, p| y.max(p[1]));
    let trim = place([0.0, master.height])[1].max(top_of(&contour));
    let rim = contour[contour.len() - 1];
    if trim - rim[1] > 1e-6 {
        contour.push([rim[0], trim]);
    }
    if spec.spare > 0.0 {
        let out = spec.spare * spec.spare_angle.to_radians().tan();
        contour.push([rim[0] + out, trim + spec.spare]);
    }
    let height = trim + spec.spare;

    // 굽 안쪽을 채우는 석고. 축을 향해 기울여야 떼어 낼 때 굽이 걸리지 않는다.
    let mut plug = Vec::new();
    if let Some(recess) = master.recess {
        let lean = recess.depth * spec.draft.to_radians().tan();
        if recess.radius - lean < 1.0 {
            return invalid("굽 안쪽이 좁아 석고를 기울일 수 없습니다. 빼기 각도를 줄여 주세요");
        }
        plug.push([recess.radius + recess.edge, 0.0]);
        plug.push([recess.radius, recess.edge]);
        plug.push([recess.radius - lean, recess.depth]);
        plug.iter_mut().for_each(|p| *p = place(*p));
    }

    let mut cavity = vec![[0.0, plug.last().map_or(floor, |p: &P| p[1])]];
    cavity.extend(plug.iter().rev());
    cavity.extend(&contour);
    cavity.push([0.0, height]);
    if !is_simple(&cavity) {
        return invalid("입술이 바깥으로 말렸거나 겉면이 겹쳐 몰드를 만들 수 없습니다");
    }

    let half_width = contour.iter().fold(0.0, |r: f64, p| r.max(p[0])) + spec.plaster;
    let has_base = spec.base || master.recess.is_some();
    let r = spec.key / 2.0;
    let bottom = if has_base { floor } else { 0.0 };
    // 아래쪽 키는 바닥 파트의 키와 겹치지 않게 띄운다.
    let reach = r + KEY_MARGIN_MM;
    let low = (bottom + 2.0 * r + 6.0).max(bottom + (height - bottom) * 0.15);
    let high = (height - reach).min(bottom + (height - bottom) * 0.85);
    let rows = if high - low >= 4.0 * r {
        vec![low, high]
    } else if high >= low {
        vec![(low + high) / 2.0]
    } else {
        return invalid(
            "몰드가 낮아 정렬 키를 놓을 자리가 없습니다. 키를 줄이거나 스페어를 높여 주세요",
        );
    };
    let beside = |y: f64| (widest(&contour, y - reach, y + reach) + half_width) / 2.0;
    let keys = rows
        .into_iter()
        .flat_map(|y| [[-beside(y), y], [beside(y), y]])
        .collect();
    // 두 키의 크기를 다르게 해 바닥 파트가 한 방향으로만 맞게 한다.
    let base_keys = if has_base {
        let x = beside(floor);
        vec![[-x, r], [x, r * SMALL_KEY]]
    } else {
        Vec::new()
    };
    Ok(Mold {
        cavity,
        half_width,
        height,
        floor,
        trim,
        has_base,
        keys,
        base_keys,
        outside: spec.outside,
        key_radius: r,
        contour,
        plug,
    })
}

/// 원점의 평면 위로 솟은 얕은 돔. 솟는 방향은 +Y이고, 다른 도형에 이어지게 평면 아래로 `skirt`만큼 잇는다.
pub(crate) fn cap(radius: f64, clearance: f64, skirt: f64) -> Result<TriangleMesh, GeometryError> {
    const STEPS: usize = 12;
    let rise = radius * KEY_RISE;
    let sphere = (radius * radius + rise * rise) / (2.0 * rise);
    let center = rise - sphere;
    let sphere = sphere + clearance;
    let from = (-center / sphere).acos();
    let foot = sphere * from.sin();
    let mut profile = vec![[0.0, -skirt], [foot, -skirt]];
    if skirt > 0.0 {
        profile.push([foot, 0.0]);
    }
    profile.extend((1..STEPS).map(|i| {
        let (s, c) = (from * (1.0 - i as f64 / STEPS as f64)).sin_cos();
        [sphere * s, center + sphere * c]
    }));
    profile.push([0.0, center + sphere]);
    revolve(&profile, 48)
}

/// 위로 솟은 도형을 앞쪽 파트의 분할면에서 뒤로 솟게 눕힌다.
pub(crate) fn turned_up([x, y, z]: [f64; 3]) -> [f64; 3] {
    [x, z, -y]
}

pub(crate) fn moved(mut mesh: TriangleMesh, to: impl Fn([f64; 3]) -> [f64; 3]) -> TriangleMesh {
    mesh.positions.iter_mut().for_each(|p| *p = to(*p));
    mesh
}

impl Mold {
    pub fn parts(&self) -> Vec<MoldPart> {
        let mut parts = vec![MoldPart::Front, MoldPart::Back];
        if self.has_base {
            parts.push(MoldPart::Base);
        }
        parts
    }

    /// 닫힌 몰드에서의 자리 그대로인 파트. 바닥면이 y=0이다.
    pub fn mesh(&self, part: MoldPart) -> Result<TriangleMesh, GeometryError> {
        let made = match part {
            MoldPart::Base => self.base()?,
            MoldPart::Front => self.half(1.0)?,
            MoldPart::Back => self.half(-1.0)?,
        };
        tidy(&made)
    }

    fn half(&self, side: f64) -> Result<TriangleMesh, GeometryError> {
        let w = self.half_width;
        let outline: Vec<P> = match self.outside {
            MoldOutside::Block => vec![[-w, 0.0], [w, 0.0], [w, side * w], [-w, side * w]],
            MoldOutside::Round => {
                let steps = RADIAL as usize / 2;
                (0..=steps)
                    .map(|i| match i {
                        0 => [w, 0.0],
                        i if i == steps => [-w, 0.0],
                        i => {
                            let (s, c) = (TAU * i as f64 / RADIAL as f64).sin_cos();
                            [w * c, side * w * s]
                        }
                    })
                    .collect()
            }
        };
        let bottom = if self.has_base { self.floor } else { 0.0 };
        let block = moved(extrude(&outline, self.height - bottom)?, |[x, y, z]| {
            [x, y + bottom, z]
        });

        let mut half = boolean(
            &block,
            &revolve(&self.hollow(OVERSHOOT_MM), RADIAL)?,
            BooleanOp::Difference,
            false,
        )?;

        // 앞쪽에 키가 솟고 뒤쪽에 구멍이 있다.
        let (clearance, op) = if side > 0.0 {
            (0.0, BooleanOp::Union)
        } else {
            (KEY_CLEARANCE_MM, BooleanOp::Difference)
        };
        for &[kx, ky] in &self.keys {
            let key = moved(cap(self.key_radius, clearance, 1.0)?, |p| {
                let [x, y, z] = turned_up(p);
                [x + kx, y + ky, z]
            });
            half = boolean(&half, &key, op, false)?;
        }
        for &[kx, radius] in &self.base_keys {
            let key = moved(cap(radius, KEY_CLEARANCE_MM, 1.0)?, |[x, y, z]| {
                [x + kx, y + self.floor, z]
            });
            half = boolean(&half, &key, BooleanOp::Difference, false)?;
        }
        Ok(half)
    }

    fn base(&self) -> Result<TriangleMesh, GeometryError> {
        let w = self.half_width;
        let mut base = match self.outside {
            MoldOutside::Block => crate::block(2.0 * w, 2.0 * w, self.floor)?,
            MoldOutside::Round => cylinder(w, self.floor, RADIAL, 1)?,
        };
        if let Some(plug) = self.plug_mesh()? {
            base = boolean(&base, &plug, BooleanOp::Union, false)?;
        }
        for &[kx, radius] in &self.base_keys {
            let key = moved(cap(radius, 0.0, 1.0)?, |[x, y, z]| {
                [x + kx, y + self.floor, z]
            });
            base = boolean(&base, &key, BooleanOp::Union, false)?;
        }
        Ok(base)
    }

    /// 앞뒤 파트가 둘러싸는 공간의 단면. 위아래로 `beyond`만큼 석고 밖까지 잇는다.
    pub(crate) fn hollow(&self, beyond: f64) -> Vec<P> {
        let mut hollow = vec![[0.0, self.floor]];
        if self.has_base && beyond > 0.0 {
            hollow = vec![
                [0.0, self.floor - beyond],
                [self.contour[0][0], self.floor - beyond],
            ];
        }
        hollow.extend(&self.contour);
        if beyond > 0.0 {
            let last = self.contour[self.contour.len() - 1];
            hollow.push([last[0], self.height + beyond]);
        }
        hollow.push([0.0, self.height + beyond]);
        hollow
    }

    /// 굽 안쪽을 채우는 석고. 바닥 파트 속으로 이어진다.
    pub(crate) fn plug_mesh(&self) -> Result<Option<TriangleMesh>, GeometryError> {
        let (Some(first), Some(last)) = (self.plug.first(), self.plug.last()) else {
            return Ok(None);
        };
        let mut profile = vec![
            [0.0, self.floor - OVERSHOOT_MM],
            [first[0], self.floor - OVERSHOOT_MM],
        ];
        profile.extend(&self.plug);
        profile.push([0.0, last[1]]);
        revolve(&profile, RADIAL).map(Some)
    }

    pub(crate) fn key_rise(&self) -> f64 {
        self.key_radius * KEY_RISE
    }

    pub(crate) fn clearance(&self) -> f64 {
        KEY_CLEARANCE_MM
    }

    /// 스페어까지 채우는 흙물의 부피(mm³)
    pub fn slip_volume(&self) -> Result<f64, GeometryError> {
        Ok(revolve(&self.cavity, RADIAL)?.volume())
    }

    /// 닫은 몰드의 석고, 흙물 자리, 키의 틈을 더하면 바깥 덩어리와 같은지 본다.
    pub fn fits(&self, parts: &[TriangleMesh]) -> Result<bool, GeometryError> {
        let w = self.half_width;
        let area = match self.outside {
            MoldOutside::Block => 4.0 * w * w,
            MoldOutside::Round => RADIAL as f64 / 2.0 * w * w * (TAU / RADIAL as f64).sin(),
        };
        let volume = |radius: f64, clearance: f64| {
            let rise = radius * KEY_RISE;
            let sphere = (radius * radius + rise * rise) / (2.0 * rise) + clearance;
            let h = rise + clearance;
            PI * h * h * (sphere - h / 3.0)
        };
        let sizes = self.keys.iter().map(|_| self.key_radius);
        let sizes: Vec<f64> = sizes.chain(self.base_keys.iter().map(|k| k[1])).collect();
        let play: f64 = sizes
            .iter()
            .map(|&r| volume(r, KEY_CLEARANCE_MM) - volume(r, 0.0))
            .sum();
        let keys: f64 = sizes.iter().map(|&r| volume(r, 0.0)).sum();
        let plaster: f64 = parts.iter().map(TriangleMesh::volume).sum();
        let left = area * self.height - self.slip_volume()? - plaster - play;
        Ok(left.abs() < keys * 0.05 + area * self.height * 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Probe;

    fn spec() -> MoldSpec {
        MoldSpec {
            outside: MoldOutside::Block,
            plaster: 30.0,
            key: 14.0,
            spare: 20.0,
            spare_angle: 10.0,
            base: false,
            draft: 3.0,
        }
    }

    fn footed() -> Master {
        Master {
            contour: vec![
                [24.0, 0.0],
                [25.0, 1.0],
                [25.0, 5.0],
                [32.0, 5.0],
                [40.0, 30.0],
                [42.0, 90.0],
            ],
            height: 90.0,
            recess: Some(Recess {
                radius: 20.0,
                depth: 5.0,
                edge: 1.0,
            }),
        }
    }

    fn flat() -> Master {
        Master {
            contour: vec![[30.0, 0.0], [45.0, 40.0], [35.0, 90.0]],
            height: 90.0,
            recess: None,
        }
    }

    #[test]
    fn parts_close_around_the_cavity_in_every_layout() {
        for master in [flat(), footed()] {
            for outside in [MoldOutside::Block, MoldOutside::Round] {
                for (base, spare) in [(false, 20.0), (true, 0.0)] {
                    let spec = MoldSpec {
                        outside,
                        base,
                        spare,
                        ..spec()
                    };
                    let mold = mold(&master, &spec, 1.13).unwrap();
                    let kinds = mold.parts();
                    let three = base || master.recess.is_some();
                    assert_eq!(kinds.len(), if three { 3 } else { 2 });
                    let parts: Vec<_> = kinds.iter().map(|&p| mold.mesh(p).unwrap()).collect();
                    for part in &parts {
                        part.validate().unwrap();
                        assert_eq!(part.shells().len(), 1);
                    }
                    assert!(mold.fits(&parts).unwrap());
                    // 하나를 빼면 맞지 않는다고 말해야 한다.
                    assert!(!mold.fits(&parts[1..]).unwrap());
                }
            }
        }
    }

    #[test]
    fn shrinkage_applies_to_the_vessel_only() {
        let made = mold(&flat(), &spec(), 1.25).unwrap();
        assert_eq!(made.floor, 30.0);
        assert!((made.trim - (30.0 + 90.0 * 1.25)).abs() < 1e-9);
        assert!((made.height - made.trim - 20.0).abs() < 1e-9);
        assert!((made.half_width - (45.0 * 1.25 + 30.0)).abs() < 1e-9);
        // 뒤쪽 파트의 안벽까지 재면 성형 크기의 반지름이 나온다.
        let back = made.mesh(MoldPart::Back).unwrap();
        let probe = Probe::new(&back);
        let (reach, _) = probe
            .first([0.0, 30.0 + 40.0 * 1.25, -0.5], [0.0, 0.0, -1.0])
            .unwrap();
        assert!((reach + 0.5 - 45.0 * 1.25).abs() < 0.05, "{reach}");
    }

    #[test]
    fn halves_pull_apart_without_catching() {
        // 분할면에서 석고 쪽으로 쏜 광선이 석고에 두 번 들어가면 걸리는 곳이 있다.
        let made = mold(&footed(), &spec(), 1.1).unwrap();
        for (part, side) in [(MoldPart::Front, 1.0), (MoldPart::Back, -1.0)] {
            let mesh = made.mesh(part).unwrap();
            let probe = Probe::new(&mesh);
            for i in 0..40 {
                for j in 0..40 {
                    let x = made.half_width * (i as f64 / 20.0 - 0.987);
                    let y = made.floor + (made.height - made.floor) * (j as f64 + 0.513) / 40.0;
                    let start = [x, y, -side * 50.0];
                    let mut at = 0.0;
                    let mut hits = 0;
                    while let Some((d, _)) =
                        probe.first([x, y, start[2] + side * (at + 1e-4)], [0.0, 0.0, side])
                    {
                        at += d + 1e-4;
                        hits += 1;
                    }
                    // 바닥 키의 구멍은 바닥 파트를 먼저 빼면 비므로 걸리지 않는다.
                    if y > made.floor + 7.0 {
                        assert_eq!(hits, 2, "{part:?} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn keys_keep_clear_of_the_cavity_and_the_outside() {
        for master in [flat(), footed()] {
            let made = mold(&master, &spec(), 1.13).unwrap();
            for &[x, y] in &made.keys {
                let near = widest(&made.contour, y - 7.0, y + 7.0);
                assert!(x.abs() - 7.0 >= near + 3.9 && x.abs() + 7.0 <= made.half_width - 3.9);
                assert!(y + 7.0 < made.height && y - 7.0 > 0.0);
            }
        }
    }

    #[test]
    fn explains_what_does_not_fit() {
        let thin = MoldSpec {
            plaster: 18.0,
            ..spec()
        };
        assert!(mold(&flat(), &thin, 1.1)
            .unwrap_err()
            .to_string()
            .contains("키"));
        let curled = Master {
            contour: vec![[30.0, 0.0], [30.0, 80.0], [50.0, 90.0], [45.0, 75.0]],
            height: 90.0,
            recess: None,
        };
        let made = mold(&curled, &spec(), 1.1);
        assert!(made.unwrap_err().to_string().contains("말렸"));
    }
}
