//! 젖은 흙이 버티는지 어림한다. 세로로 자른 단면에서 벽의 두께와 눕듯이 뻗은 곳을 잰다.

use crate::mesh::TriangleMesh;
use crate::texture::{each, half_section, Track};
use std::f64::consts::TAU;

type P = [f64; 2];

/// 벽이 눕듯이 뻗어 제 무게로 처지기 쉬운 곳.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Droop {
    /// 뻗기 시작하는 높이
    pub height: f64,
    /// 옆으로 뻗은 거리
    pub reach: f64,
    /// 안쪽으로 오므라드는 어깨인지. 아니면 바깥으로 벌어진 전이다.
    pub inward: bool,
    /// 흙이 버티는 힘에 견준 부담. 1을 넘으면 처지기 쉽다.
    pub load: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub droop: Option<Droop>,
    /// 가장 두꺼운 곳의 두께와 높이. 바닥과 벽이 만나는 구석도 센다.
    pub thickest: P,
    /// 입술을 뺀 벽에서 가장 얇은 두께
    pub thinnest: f64,
}

/// 갓 성형한 흙이 흐르기 시작하는 응력(kPa).
///
/// 물레용 소지에서 잰 흐름 응력은 60kPa쯤이다(변형률 0.15). 더 무른 흙과, 마를 때까지 천천히 늘어지는 것을 헤아려 삼분의 일로 본다.
const HOLDS_KPA: f64 = 20.0;
/// 세로에서 이보다 누운 곳을 뻗은 것으로 본다(도).
const LYING_DEG: f64 = 60.0;
const AROUND: usize = 8;

/// `body`는 성형 크기의 몸통, `density`는 젖은 흙의 밀도(g/cm³). 안쪽이 없는 형상이면 `None`.
pub fn stand(body: &TriangleMesh, density: f64) -> Option<Stand> {
    let (lo, hi) = body.bounds()?;
    let center = [(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let cuts = each(AROUND, |i| {
        let (s, c) = (TAU * i as f64 / AROUND as f64).sin_cos();
        let mut turned = body.clone();
        for p in &mut turned.positions {
            let [x, z] = [p[0] - center[0], p[2] - center[1]];
            *p = [x * c + z * s, p[1] - lo[1], z * c - x * s];
        }
        half_section(&turned).and_then(|half| read(&half, density))
    });
    cuts.into_iter().flatten().reduce(|a, b| Stand {
        droop: match (a.droop, b.droop) {
            (Some(x), Some(y)) => Some(if x.load >= y.load { x } else { y }),
            (x, y) => x.or(y),
        },
        thickest: if a.thickest[0] >= b.thickest[0] {
            a.thickest
        } else {
            b.thickest
        },
        thinnest: a.thinnest.min(b.thinnest),
    })
}

/// 바닥 가운데에서 겉을 따라 입구를 넘어 안쪽 가운데로 돌아오는 선을 읽는다.
fn read(half: &[P], density: f64) -> Option<Stand> {
    let top = half.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let rim = half.iter().position(|p| p[1] > top - 1e-6)?;
    let back = half.iter().rposition(|p| p[1] > top - 1e-6)?;
    if rim == 0 || back + 2 >= half.len() || half[half.len() - 1][1] > top - 1.0 {
        return None;
    }
    let outside = Track::new(half[..=rim].to_vec());
    let inside = &half[back..];
    // 입술은 둥글려 얇아지는 것이 당연하므로 뺀다.
    let wall: Vec<(f64, f64)> = inside
        .iter()
        .map(|p| (outside.nearest(*p).1, p[1]))
        .filter(|(thick, y)| *y < top - (1.5 * thick).max(3.0))
        .collect();
    let (thick, at) = wall.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0))?;
    let thinnest = wall.iter().map(|w| w.0).fold(f64::MAX, f64::min);

    let start = half[..=rim].iter().rposition(|p| p[1] < 1.0)?;
    let inner = Track::new(inside.to_vec());
    let line = &half[start..=rim];
    let limit = LYING_DEG.to_radians().tan();
    // 1mm짜리 띠의 무게(N)를 두께와 길이에서 얻는 값
    let weight = density * 9.81e-6;
    let mut droop: Option<Droop> = None;
    let mut i = 0;
    while i + 1 < line.len() {
        let side = (line[i + 1][0] - line[i][0]).signum();
        let lying = |k: usize| {
            let [dx, dy] = [line[k + 1][0] - line[k][0], line[k + 1][1] - line[k][1]];
            dx * side > limit * dy.max(0.0) && dx * side > 0.0
        };
        if !lying(i) {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end + 1 < line.len() && lying(end) {
            end += 1;
        }
        let reach = (line[end][0] - line[i][0]).abs();
        let middle = |k: usize| [0, 1].map(|a| (line[k][a] + line[k + 1][a]) / 2.0);
        let thickness = inner.nearest(line[i]).1;
        if reach > thickness {
            // 뻗기 시작하는 자리에 걸리는 부담. 어깨에는 위에 얹힌 목까지 실리지만,
            // 벌어진 벽이 다시 서면 둥근 테가 되어 스스로 버틴다.
            let far = if side < 0.0 { line.len() - 1 } else { end };
            let turn: f64 = (i..far)
                .map(|k| {
                    let long = (line[k + 1][0] - line[k][0]).hypot(line[k + 1][1] - line[k][1]);
                    let arm = ((middle(k)[0] - line[i][0]) * side).max(0.0).min(reach);
                    // 바깥으로 갈수록 둘레가 길어 더 무겁다.
                    let spread = middle(k)[0] / line[i][0].max(1.0);
                    weight * inner.nearest(middle(k)).1 * long * arm * spread
                })
                .sum();
            // 오므라드는 어깨는 둘레가 서로 맞버티므로 절반만 휜다.
            let share = if side < 0.0 { 0.5 } else { 1.0 };
            // N/mm²를 kPa로
            let load = share * 6.0 * turn / thickness.powi(2) * 1000.0 / HOLDS_KPA;
            if droop.is_none_or(|d| load > d.load) {
                droop = Some(Droop {
                    height: line[i][1],
                    reach,
                    inward: side < 0.0,
                    load,
                });
            }
        }
        i = end;
    }
    Some(Stand {
        droop,
        thickest: [thick, at],
        thinnest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cup, cylinder, revolve};

    /// 두께 6mm의 벽 위에서 `reach`만큼 평평하게 벌어진 전
    fn flanged(reach: f64) -> TriangleMesh {
        let r = 40.0;
        let profile = [
            [0.0, 0.0],
            [r, 0.0],
            [r, 60.0],
            [r + reach, 62.0],
            [r + reach, 68.0],
            [r - 6.0, 66.0],
            [r - 6.0, 6.0],
            [0.0, 6.0],
        ];
        revolve(&profile, 96).unwrap()
    }

    #[test]
    fn long_flat_rims_droop() {
        let upright = stand(&cup(40.0, 90.0, 5.0, 96).unwrap(), 1.9).unwrap();
        assert_eq!(upright.droop, None);
        assert!((upright.thinnest - 5.0).abs() < 0.1, "{upright:?}");
        let load = |reach| {
            stand(&flanged(reach), 1.9)
                .unwrap()
                .droop
                .map_or(0.0, |d| d.load)
        };
        assert!(load(12.0) < 0.5, "{}", load(12.0));
        assert!(load(70.0) > 1.0, "{}", load(70.0));
        let droop = stand(&flanged(70.0), 1.9).unwrap().droop.unwrap();
        assert!(!droop.inward);
        assert!((droop.height - 60.0).abs() < 1.0 && (droop.reach - 70.0).abs() < 1.0);
    }

    #[test]
    fn thick_floors_are_found_and_solids_are_skipped() {
        let profile = [
            [0.0, 0.0],
            [40.0, 0.0],
            [40.0, 80.0],
            [36.0, 80.0],
            [36.0, 18.0],
            [0.0, 18.0],
        ];
        let pot = stand(&revolve(&profile, 96).unwrap(), 1.9).unwrap();
        assert!((pot.thickest[0] - 18.0).abs() < 0.1, "{pot:?}");
        assert!((pot.thinnest - 4.0).abs() < 0.1, "{pot:?}");
        assert_eq!(stand(&cylinder(30.0, 60.0, 64, 1).unwrap(), 1.9), None);
    }
}
