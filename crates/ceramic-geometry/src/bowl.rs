use crate::polygon::is_simple;
use crate::{positive, revolve, GeometryError, Master, TriangleMesh};
use std::f64::consts::PI;

const WALL_STEPS: usize = 32;
const LIP_STEPS: usize = 12;

/// 둥근 바닥에서 벽이 이어지고 입술이 둥근 볼.
#[derive(Debug, Clone, PartialEq)]
pub struct Bowl {
    /// 바닥에서 입술 꼭대기까지의 바깥 단면
    outer: Vec<[f64; 2]>,
    /// 입술 꼭대기에서 안쪽 바닥까지의 단면. 첫 점은 `outer`의 끝점과 같다.
    inner: Vec<[f64; 2]>,
}

/// `foot`은 바닥에 닿는 평평한 부분의 지름. 0이면 바닥까지 둥글다.
pub fn bowl(diameter: f64, height: f64, foot: f64, wall: f64) -> Result<Bowl, GeometryError> {
    positive(diameter, "지름")?;
    positive(height, "높이")?;
    positive(wall, "두께")?;
    if !(0.0..diameter - 2.0 * wall).contains(&foot) {
        return Err(GeometryError::InvalidProfile(
            "바닥 지름은 입구 안쪽 지름보다 작아야 합니다",
        ));
    }
    let (r, f, lip) = (diameter / 2.0, foot / 2.0, wall / 2.0);
    // 벽은 바닥에서 수평으로 시작해 입구에서 수직으로 끝나는 타원 4분의 1이다.
    let (a, b) = (r - f, height - lip);
    if b <= wall {
        return Err(GeometryError::InvalidDimension("두께"));
    }
    let mut outer = Vec::new();
    let mut inside = Vec::new();
    for i in 0..=WALL_STEPS {
        let (s, c) = (PI / 2.0 * i as f64 / WALL_STEPS as f64).sin_cos();
        let (x, y) = (f + a * s, b * (1.0 - c));
        // 바깥을 향하는 법선
        let (nx, ny) = (b * s, -a * c);
        let n = nx.hypot(ny);
        outer.push([x, y]);
        inside.push([x - wall * nx / n, y - wall * ny / n]);
    }
    // 바닥 곡면이 두께보다 급하게 휘면 안쪽 선이 접힌다. 벽이 얇아지는 그 부분만 걷어 낸다.
    let kept: Vec<_> = inside
        .into_iter()
        .filter(|p| {
            outer
                .windows(2)
                .all(|w| distance(*p, w[0], w[1]) > wall * 0.995)
        })
        .collect();
    let arc = |from: usize, to: usize| {
        (from..=to).map(move |i| {
            let (s, c) = (PI * i as f64 / LIP_STEPS as f64).sin_cos();
            [r - lip + lip * c, b + lip * s]
        })
    };
    outer.extend(arc(1, LIP_STEPS / 2));
    let mut inner: Vec<_> = arc(LIP_STEPS / 2, LIP_STEPS - 1).collect();
    inner.extend(kept.into_iter().rev());
    // 축 위의 점은 단면을 닫을 때 따로 넣는다.
    outer.retain(|p| p[0] > 1e-9);
    inner.retain(|p| p[0] > 1e-9);

    let bowl = Bowl { outer, inner };
    if inner_folds(&bowl.inner) || !is_simple(&bowl.profile(wall)) {
        return Err(GeometryError::InvalidProfile(
            "벽이 두꺼워 안쪽 곡면이 접힙니다. 두께를 줄이거나 지름과 높이를 늘려 주세요",
        ));
    }
    Ok(bowl)
}

fn distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy);
    let t = t.clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// 안쪽 면은 바닥으로 갈수록 축에 가까워지고 낮아져야 한다.
fn inner_folds(inner: &[[f64; 2]]) -> bool {
    inner
        .windows(2)
        .any(|w| w[1][0] > w[0][0] + 1e-9 || w[1][1] > w[0][1] + 1e-9)
}

impl Bowl {
    fn floor(&self) -> f64 {
        self.inner[self.inner.len() - 1][1]
    }

    fn profile(&self, floor: f64) -> Vec<[f64; 2]> {
        let mut profile = vec![[0.0, 0.0]];
        profile.extend(&self.outer);
        profile.extend(&self.inner[1..]);
        profile.push([0.0, floor]);
        profile
    }

    /// 몰드로 뜰 겉모양. 입술의 둥근 부분은 곧게 세운다.
    pub fn master(&self) -> Master {
        Master {
            contour: self.outer[..self.outer.len() - LIP_STEPS / 2].to_vec(),
            height: self.outer[self.outer.len() - 1][1],
            recess: None,
        }
    }

    pub fn mesh(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        revolve(&self.profile(self.floor()), radial)
    }

    /// 입술 꼭대기까지 채운 안쪽 공간. 벽과 닿는 면은 볼의 안쪽 면과 정확히 같다.
    pub fn cavity(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        let mut profile = vec![[0.0, self.floor()]];
        profile.extend(self.inner.iter().rev());
        profile.push([0.0, self.inner[0][1]]);
        revolve(&profile, radial)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thinnest;

    #[test]
    fn bowls_have_even_walls() {
        for (d, h, f, w) in [
            (110.0, 60.0, 40.0, 6.0),
            (110.0, 60.0, 0.0, 6.0),
            (60.0, 80.0, 20.0, 8.0),
            (260.0, 45.0, 120.0, 7.0),
        ] {
            let bowl = bowl(d, h, f, w).unwrap();
            let mesh = bowl.mesh(128).unwrap();
            assert_eq!(mesh.validate(), Ok(()), "{d}");
            let (lo, hi) = mesh.bounds().unwrap();
            assert!((hi[0] - d / 2.0).abs() < 1e-9 && (hi[1] - h).abs() < 1e-9 && lo[1] == 0.0);
            let wall = thinnest(&mesh).unwrap().0;
            assert!(wall > w * 0.97 && wall < w * 1.03, "{d}: {wall}");
            // 흙과 안쪽 공간을 더하면 속이 찬 볼이 된다.
            let space = bowl.cavity(128).unwrap();
            assert_eq!(space.validate(), Ok(()));
        }
    }

    #[test]
    fn impossible_bowls_are_refused() {
        assert!(bowl(100.0, 50.0, 95.0, 5.0).is_err());
        assert!(bowl(100.0, 5.0, 40.0, 5.0).is_err());
        assert!(bowl(100.0, f64::NAN, 40.0, 5.0).is_err());
    }
}
