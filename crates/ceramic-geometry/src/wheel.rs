//! 물레 기물. 바깥 선과 두께로 단면을 만들어 회전축 둘레로 돌린다.

use crate::curve::smooth;
use crate::polygon::is_simple;
use crate::sweep::tangents;
use crate::{positive, revolve, GeometryError, Master, Recess, TriangleMesh};

type P = [f64; 2];

/// 굽 모서리는 이가 나가지 않게 이만큼 접는다.
const EDGE_MM: f64 = 0.8;
const ROUND_STEPS: usize = 10;
/// 사분원을 근사하는 베지어 조절점 비율
const ARC: f64 = 0.552_284_749_8;

/// 깎아서 만드는 굽.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foot {
    /// 바닥에 닿는 고리의 바깥지름. 바깥 선보다 넓으면 바깥은 깎지 않고 안굽만 판다.
    pub diameter: f64,
    pub height: f64,
    /// 고리의 폭
    pub width: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lip {
    /// 0이면 평평하고 1이면 반원이다.
    pub roundness: f64,
    /// 윗면의 기울기(도). 양수면 안쪽이 높다.
    pub tilt: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spec<'a> {
    /// 바닥에서 입구까지 바깥 선이 지나는 `[반지름, 높이]` 점. 굽을 깎기 전의 모양이다.
    pub outer: &'a [P],
    /// 안쪽 바닥에서 입구까지 직접 정한 안쪽 선. 없으면 `wall`만큼 들여서 만든다.
    pub inner: Option<&'a [P]>,
    pub wall: f64,
    /// 가운데 바닥 두께. 안쪽 선을 직접 정하면 쓰지 않는다.
    pub floor: f64,
    /// 안쪽 바닥과 벽 사이를 둥글리는 크기
    pub corner: f64,
    pub foot: Option<Foot>,
    pub lip: Lip,
}

/// 물레 기물의 단면. 점은 모두 `[반지름, 높이]`다.
#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    /// 밑면의 축에서 시작해 바깥 선과 입술, 안쪽 선을 지나 안쪽 바닥의 축에서 끝난다.
    pub profile: Vec<P>,
    /// 바닥에 닿는 곳에서 가장 높은 곳까지의 바깥 윤곽
    pub silhouette: Vec<P>,
    /// 바닥에 닿는 곳에서 입구까지, 입술을 둥글리기 전의 겉면
    pub contour: Vec<P>,
    /// 굽을 깎기 전, 물레에서 뽑은 바깥 선. 아래에서 위로.
    pub thrown: Vec<P>,
    /// 둥글리기 전의 안쪽 선. 아래에서 위로.
    pub inner: Vec<P>,
    /// 안쪽 바닥의 높이
    pub floor: f64,
    /// 굽 안쪽 천장의 높이. 굽이 없으면 0.
    pub recess: f64,
    /// 입술에서 가장 넓은 곳의 지름
    pub rim: f64,
    /// 바닥에 닿는 부분의 바깥지름. 모서리를 접기 전의 크기다.
    pub base: f64,
}

fn invalid<T>(message: &'static str) -> Result<T, GeometryError> {
    Err(GeometryError::InvalidProfile(message))
}

fn gap(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn mix(a: P, b: P, t: f64) -> P {
    [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn curve(points: &[P]) -> Result<Vec<P>, GeometryError> {
    if points.len() < 2 {
        return invalid("선에 점이 2개 이상 필요합니다");
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return invalid("유한하지 않은 좌표");
    }
    if points.windows(2).any(|w| gap(w[0], w[1]) < 1e-6) {
        return invalid("선에 연속으로 겹친 점");
    }
    Ok(smooth(points))
}

/// 선 끝에서 `length`만큼 잘라 낸다.
fn trim_end(line: &mut Vec<P>, mut length: f64) {
    while line.len() >= 2 && length > 0.0 {
        let (a, b) = (line[line.len() - 2], line[line.len() - 1]);
        let step = gap(a, b);
        line.pop();
        if step > length {
            line.push(mix(b, a, length / step));
            return;
        }
        length -= step;
    }
}

fn length(line: &[P]) -> f64 {
    line.windows(2).map(|w| gap(w[0], w[1])).sum()
}

/// `line` 끝의 모서리에서 `to` 쪽으로 꺾이는 곳을 `size`만큼 둥글린다.
fn round_corner(line: &mut Vec<P>, to: P, size: f64) {
    let corner = line[line.len() - 1];
    let size = size.min(length(line) * 0.8).min(gap(corner, to));
    if size < 1e-3 {
        return;
    }
    trim_end(line, size);
    let from = line[line.len() - 1];
    let end = mix(corner, to, size / gap(corner, to));
    // 휜 선에서도 꺾이지 않게 선이 가던 방향으로 이어 간다.
    let before = line[line.len().saturating_sub(2)];
    let reach = ARC * gap(from, corner);
    let c1 = match gap(before, from) {
        step if step > 1e-9 => mix(before, from, 1.0 + reach / step),
        _ => mix(from, corner, ARC),
    };
    let c2 = mix(end, corner, ARC);
    line.extend((1..=ROUND_STEPS).map(|i| {
        let t = i as f64 / ROUND_STEPS as f64;
        let u = 1.0 - t;
        [0, 1].map(|k| {
            u * u * u * from[k]
                + 3.0 * u * u * t * c1[k]
                + 3.0 * u * t * t * c2[k]
                + t * t * t * end[k]
        })
    }));
}

fn closest(p: P, a: P, b: P) -> P {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + t * dx, a[1] + t * dy]
}

/// 높이 `y`보다 아래에서 시작한 부분을 걷어 내고 그 높이에서 시작하게 한다.
fn start_at(line: &[P], y: f64) -> Option<Vec<P>> {
    let first = line.iter().position(|p| p[1] > y)?;
    if first == 0 {
        return Some(line.to_vec());
    }
    let (a, b) = (line[first - 1], line[first]);
    let start = mix(a, b, (y - a[1]) / (b[1] - a[1]));
    let mut out = vec![start];
    out.extend(line[first..].iter().filter(|p| gap(**p, start) > 1e-9));
    Some(out)
}

/// 물레 기물의 단면을 만든다.
pub fn wheel(spec: &Spec) -> Result<Wheel, GeometryError> {
    positive(spec.wall, "벽 두께")?;
    positive(spec.floor, "바닥 두께")?;
    let Lip { roundness, tilt } = spec.lip;
    if !(0.0..=1.0).contains(&roundness) || !(-60.0..=60.0).contains(&tilt) {
        return Err(GeometryError::InvalidDimension("입술"));
    }
    if !(spec.corner.is_finite() && spec.corner >= 0.0) {
        return Err(GeometryError::InvalidDimension("안쪽 바닥 둥글기"));
    }
    let mut thrown = curve(spec.outer)?;
    let bottom = thrown[0][1];
    thrown.iter_mut().for_each(|p| p[1] -= bottom);
    if thrown.iter().any(|p| p[0] <= 0.0) {
        return invalid("바깥 선이 회전축을 넘었습니다");
    }
    if thrown[1..].iter().any(|p| p[1] <= 0.0) {
        return invalid("바깥 선이 바닥보다 내려갔습니다");
    }

    // 밑면: 축에서 바닥에 닿는 고리를 지나 바깥 선까지
    let recess = spec.foot.map_or(0.0, |foot| foot.height);
    let mut under: Vec<P> = Vec::new();
    let ring_start;
    let mut base = 2.0 * thrown[0][0];
    let body = match spec.foot {
        None => {
            under.push([0.0, 0.0]);
            ring_start = under.len();
            thrown.clone()
        }
        Some(foot) => {
            positive(foot.diameter, "굽 지름")?;
            positive(foot.height, "굽 높이")?;
            positive(foot.width, "굽 폭")?;
            let Some(body) = start_at(&thrown, foot.height) else {
                return invalid("굽이 기물보다 높습니다");
            };
            let waist = thrown
                .iter()
                .take_while(|p| p[1] <= foot.height)
                .map(|p| p[0])
                .fold(body[0][0], f64::min);
            let trims_outside = foot.diameter / 2.0 < waist - 0.05;
            let outside = if trims_outside {
                foot.diameter / 2.0
            } else {
                waist
            };
            let inside = outside - foot.width;
            if inside < 1.0 {
                return invalid(
                    "굽 폭이 넓어 안쪽을 팔 수 없습니다. 폭을 줄이거나 지름을 늘려 주세요",
                );
            }
            let edge = EDGE_MM.min(foot.width / 4.0).min(foot.height / 3.0);
            under.push([0.0, recess]);
            under.push([inside, recess]);
            under.push([inside, edge]);
            under.push([inside + edge, 0.0]);
            if trims_outside {
                base = foot.diameter;
                ring_start = under.len();
                under.push([outside - edge, 0.0]);
                under.push([outside, edge]);
                under.push([outside, recess]);
                body
            } else {
                // 안굽만 판다. 바깥 윤곽은 물레에서 뽑은 그대로다.
                let mut whole = thrown.clone();
                let start = whole[0];
                whole[0] = [start[0] - edge, 0.0];
                if let Some(rest) = start_at(&thrown, edge) {
                    whole.truncate(1);
                    whole.extend(rest);
                }
                ring_start = under.len();
                whole
            }
        }
    };

    let floor = match spec.inner {
        Some(points) => points.first().map_or(0.0, |p| p[1] - bottom),
        None => recess + spec.floor,
    };
    if floor <= recess {
        return invalid("안쪽 바닥이 밑면보다 낮습니다");
    }
    // 바깥 윤곽(밑면의 깎인 부분 포함)에서 벽 두께만큼 떨어져야 한다.
    let mut contour = under[ring_start..].to_vec();
    contour.extend(&body);

    let mut inner = match spec.inner {
        Some(points) => {
            let mut line = curve(points)?;
            line.iter_mut().for_each(|p| p[1] -= bottom);
            line
        }
        None => inset(&body, &contour, spec.wall, floor)?,
    };
    if inner.iter().any(|p| p[0] <= 0.0) {
        return invalid("안쪽 선이 회전축을 넘었습니다");
    }
    let guide = inner.clone();

    // 입술: 바깥 선과 안쪽 선의 끝을 잇고 모서리를 둥글린다.
    let mut outside = body.clone();
    let raise = |line: &mut Vec<P>, by: f64| {
        let n = line.len();
        let (a, b) = (line[n - 2], line[n - 1]);
        line.push(mix(a, b, 1.0 + by / gap(a, b)));
    };
    if spec.inner.is_none() && tilt != 0.0 {
        let by = spec.wall * tilt.abs().to_radians().tan();
        raise(if tilt > 0.0 { &mut inner } else { &mut outside }, by);
    }
    let (a, b) = (outside[outside.len() - 1], inner[inner.len() - 1]);
    let size = roundness * gap(a, b) / 2.0 * 0.999;
    round_corner(&mut outside, b, size);
    // 둥글린 부분이 있으면 그 시작점부터 본다.
    let lip = if size < 1e-3 { 1 } else { ROUND_STEPS + 1 };
    let rim = outside[outside.len() - lip..]
        .iter()
        .fold(0.0, |r: f64, p| r.max(p[0]));
    round_corner(&mut inner, a, size);
    inner.reverse();
    let end = inner[inner.len() - 1];
    if end[1] > floor + 1e-9 {
        inner.push([end[0], floor]);
    }
    let corner = spec.corner.min(inner[inner.len() - 1][0] * 0.9);
    round_corner(&mut inner, [0.0, floor], corner);
    inner.retain(|p| p[0] > 1e-6);

    let mut profile = under;
    profile.extend(&outside);
    profile.extend(&inner);
    profile.push([0.0, floor]);
    profile.dedup_by(|a, b| gap(*a, *b) < 1e-6);
    if !is_simple(&profile) {
        return invalid(if spec.inner.is_some() {
            "안쪽 선이 바깥 선이나 밑면과 만납니다. 안쪽 선을 옮겨 주세요"
        } else {
            "벽이 곡선에 비해 두꺼워 단면이 겹칩니다. 두께를 줄이거나 안쪽 선을 직접 고쳐 주세요"
        });
    }
    let silhouette = profile[ring_start..=highest(&profile)].to_vec();
    Ok(Wheel {
        profile,
        silhouette,
        contour,
        thrown,
        inner: guide,
        floor,
        recess,
        rim: 2.0 * rim,
        base,
    })
}

/// 바깥 선을 `wall`만큼 들인 안쪽 선. 아래에서 위로, 높이 `floor`에서 시작한다.
fn inset(body: &[P], contour: &[P], wall: f64, floor: f64) -> Result<Vec<P>, GeometryError> {
    let offset: Vec<P> = body
        .iter()
        .zip(tangents(body)?)
        .map(|(p, [tx, ty])| [p[0] - ty * wall, p[1] + tx * wall])
        .collect();
    // 급하게 휜 곳에서는 들인 선이 접힌다. 벽이 얇아지는 그 부분만 걷어 낸다.
    let sound = |p: &P| {
        contour
            .windows(2)
            .all(|w| gap(*p, closest(*p, w[0], w[1])) > wall * 0.995)
    };
    let mut line = Vec::new();
    for p in offset.iter().rev().filter(|p| sound(p)) {
        if p[1] < floor || p[0] <= 0.5 {
            break;
        }
        line.push(*p);
    }
    let rim = offset[offset.len() - 1];
    if line.len() < 2 || line[0] != rim {
        return invalid("벽이나 바닥이 두꺼워 안쪽 공간이 생기지 않습니다");
    }
    // 마지막으로 남은 점에서 바닥까지 잇는다.
    let last = line[line.len() - 1];
    let next = offset
        .iter()
        .rev()
        .filter(|p| sound(p))
        .find(|p| p[1] < floor && p[0] > 0.5);
    let landing = match next {
        Some(below) if below[1] < last[1] => {
            mix(last, *below, (last[1] - floor) / (last[1] - below[1]))
        }
        _ => [last[0], floor],
    };
    if gap(landing, last) > 1e-6 {
        line.push(landing);
    } else {
        *line.last_mut().expect("바로 위에서 확인했다") = landing;
    }
    line.reverse();
    Ok(line)
}

fn highest(profile: &[P]) -> usize {
    (0..profile.len())
        .max_by(|&a, &b| profile[a][1].total_cmp(&profile[b][1]))
        .expect("단면은 비어 있지 않다")
}

impl Wheel {
    pub fn mesh(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        revolve(&self.profile, radial)
    }

    /// 가장 높은 곳까지 채운 안쪽 공간. 벽과 닿는 면은 기물의 안쪽 면과 정확히 같다.
    pub fn cavity(&self, radial: u32) -> Result<TriangleMesh, GeometryError> {
        let top = highest(&self.profile);
        let mut profile = vec![[0.0, self.floor]];
        profile.extend(self.profile[top..self.profile.len() - 1].iter().rev());
        profile.push([0.0, self.profile[top][1]]);
        revolve(&profile, radial)
    }

    /// 몰드로 뜰 겉모양
    pub fn master(&self) -> Master {
        let recess = (self.recess > 0.0).then(|| Recess {
            radius: self.profile[1][0],
            depth: self.recess,
            edge: self.profile[2][1],
        });
        Master {
            contour: self.contour.clone(),
            height: self.height(),
            recess,
        }
    }

    pub fn height(&self) -> f64 {
        self.profile[highest(&self.profile)][1]
    }

    /// 가장 넓은 곳의 지름과 높이
    pub fn widest(&self) -> (f64, f64) {
        let p = self
            .profile
            .iter()
            .max_by(|a, b| a[0].total_cmp(&b[0]))
            .expect("단면은 비어 있지 않다");
        (2.0 * p[0], p[1])
    }

    /// 높이 `y` 근처의 안쪽 선에서 잰 벽 두께와 그 안팎의 점
    pub fn wall_at(&self, y: f64) -> (f64, P, P) {
        let near = |p: &&P| (p[1] - y).abs();
        let inside = *self
            .inner
            .iter()
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .expect("안쪽 선은 비어 있지 않다");
        self.silhouette
            .windows(2)
            .map(|w| {
                let on = closest(inside, w[0], w[1]);
                (gap(inside, on), inside, on)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("바깥 윤곽은 비어 있지 않다")
    }

    /// 안쪽 선을 `count`개의 점으로 간추린 것. 직접 고치기 시작할 때 쓴다.
    pub fn inner_control(&self, count: usize) -> Vec<P> {
        let total = length(&self.inner);
        let mut out = Vec::with_capacity(count);
        let mut travelled = 0.0;
        for w in self.inner.windows(2) {
            let step = gap(w[0], w[1]);
            while out.len() + 1 < count
                && total * out.len() as f64 / (count - 1) as f64 <= travelled + step
            {
                let at = total * out.len() as f64 / (count - 1) as f64;
                out.push(mix(w[0], w[1], (at - travelled) / step));
            }
            travelled += step;
        }
        out.truncate(count - 1);
        out.push(self.inner[self.inner.len() - 1]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thinnest;

    const CUP: [P; 4] = [[30.0, 0.0], [38.0, 12.0], [41.0, 45.0], [42.0, 92.0]];
    const VASE: [P; 6] = [
        [38.0, 0.0],
        [58.0, 45.0],
        [62.0, 90.0],
        [34.0, 150.0],
        [24.0, 175.0],
        [32.0, 200.0],
    ];
    const BOWL: [P; 4] = [[30.0, 0.0], [52.0, 18.0], [70.0, 42.0], [78.0, 68.0]];
    const PLATE: [P; 3] = [[55.0, 0.0], [90.0, 10.0], [112.0, 22.0]];

    fn spec(outer: &[P]) -> Spec<'_> {
        Spec {
            outer,
            inner: None,
            wall: 4.0,
            floor: 5.0,
            corner: 8.0,
            foot: None,
            lip: Lip {
                roundness: 1.0,
                tilt: 0.0,
            },
        }
    }

    fn foot(diameter: f64) -> Option<Foot> {
        Some(Foot {
            diameter,
            height: 6.0,
            width: 5.0,
        })
    }

    #[test]
    fn vessels_are_closed_and_keep_their_thickness() {
        for (name, outer, ring) in [
            ("컵", &CUP[..], 50.0),
            ("화병", &VASE[..], 66.0),
            ("그릇", &BOWL[..], 54.0),
            ("접시", &PLATE[..], 105.0),
        ] {
            for foot in [None, foot(ring), foot(500.0)] {
                for (roundness, tilt) in [(0.0, 0.0), (0.5, 20.0), (1.0, 0.0), (1.0, -30.0)] {
                    let spec = Spec {
                        foot,
                        lip: Lip { roundness, tilt },
                        ..spec(outer)
                    };
                    let case = format!("{name} {foot:?} {roundness} {tilt}");
                    let w = wheel(&spec).unwrap_or_else(|e| panic!("{case}: {e}"));
                    let mesh = w.mesh(96).unwrap();
                    assert_eq!(mesh.validate(), Ok(()), "{case}");
                    let space = w.cavity(96).unwrap();
                    assert_eq!(space.validate(), Ok(()), "{case}");
                    let thin = thinnest(&mesh).unwrap();
                    // 비스듬히 자른 입술 끝을 빼면 벽 두께가 지켜진다.
                    if tilt == 0.0 {
                        assert!(thin.0 > 3.8, "{case}: {thin:?}");
                    }
                    assert!((w.floor - w.recess - 5.0).abs() < 1e-9);
                }
            }
        }
    }

    #[test]
    fn trimming_a_foot_only_removes_clay() {
        for (outer, ring) in [(&CUP[..], 50.0), (&BOWL[..], 54.0), (&PLATE[..], 105.0)] {
            let trimmed = wheel(&Spec {
                foot: foot(ring),
                ..spec(outer)
            })
            .unwrap();
            let thrown = wheel(&Spec {
                floor: trimmed.floor,
                ..spec(outer)
            })
            .unwrap();
            assert!((trimmed.base - ring).abs() < 1e-9);
            assert!((trimmed.height() - thrown.height()).abs() < 1e-9);
            let removed = thrown.mesh(96).unwrap().volume() - trimmed.mesh(96).unwrap().volume();
            assert!(removed > 0.0);
        }
    }

    #[test]
    fn inner_line_can_be_taken_over_and_edited() {
        let auto = wheel(&spec(&VASE)).unwrap();
        let mut control = auto.inner_control(7);
        assert_eq!(control.len(), 7);
        let direct = |inner: &[P]| {
            wheel(&Spec {
                inner: Some(inner),
                ..spec(&VASE)
            })
        };
        // 넘겨받은 직후의 모양은 거의 그대로다.
        let same = direct(&control).unwrap();
        let ratio = same.mesh(96).unwrap().volume() / auto.mesh(96).unwrap().volume();
        assert!((ratio - 1.0).abs() < 0.03, "{ratio}");
        control[3][0] -= 6.0;
        let thick = direct(&control).unwrap();
        assert!(thick.mesh(96).unwrap().volume() > same.mesh(96).unwrap().volume());
        control[3][0] += 30.0;
        assert!(direct(&control).is_err());
    }

    #[test]
    fn impossible_sections_are_refused() {
        let cup = spec(&CUP);
        for bad in [
            Spec {
                wall: 45.0,
                ..cup.clone()
            },
            Spec {
                wall: 0.0,
                ..cup.clone()
            },
            Spec {
                floor: 100.0,
                ..cup.clone()
            },
            Spec {
                corner: f64::NAN,
                ..cup.clone()
            },
            Spec {
                foot: Some(Foot {
                    diameter: 50.0,
                    height: 200.0,
                    width: 5.0,
                }),
                ..cup.clone()
            },
            Spec {
                foot: Some(Foot {
                    diameter: 50.0,
                    height: 5.0,
                    width: 30.0,
                }),
                ..cup.clone()
            },
            Spec {
                lip: Lip {
                    roundness: 2.0,
                    tilt: 0.0,
                },
                ..cup.clone()
            },
            Spec {
                outer: &[[30.0, 0.0]],
                ..cup.clone()
            },
            Spec {
                outer: &[[30.0, 0.0], [-5.0, 50.0]],
                ..cup.clone()
            },
            Spec {
                outer: &[[30.0, 0.0], [40.0, -20.0], [50.0, 40.0]],
                ..cup.clone()
            },
        ] {
            assert!(wheel(&bad).is_err(), "{bad:?}");
        }
    }
}
