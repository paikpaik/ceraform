//! 제어점을 지나는 부드러운 곡선.

const STEPS_PER_SPAN: usize = 12;

/// 제어점을 잇는 곡선을 잘게 나눈 경로.
pub(crate) fn smooth(control: &[[f64; 2]]) -> Vec<[f64; 2]> {
    smooth_by(control, STEPS_PER_SPAN)
}

/// 점 사이를 `steps`로 나누는 `smooth`.
pub(crate) fn smooth_by(control: &[[f64; 2]], steps: usize) -> Vec<[f64; 2]> {
    let Some(&last) = control.last() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(control.len() * steps);
    for [a, b, c, d] in spans(control) {
        out.extend((0..steps).map(|s| {
            let t = s as f64 / steps as f64;
            let u = 1.0 - t;
            [0, 1].map(|k| {
                u * u * u * a[k]
                    + 3.0 * u * u * t * b[k]
                    + 3.0 * u * t * t * c[k]
                    + t * t * t * d[k]
            })
        }));
    }
    out.push(last);
    out
}

/// 모든 점을 지나는 centripetal Catmull-Rom 곡선의 베지어 구간.
///
/// 점 간격이 고르지 않아도 곡선이 꼬이지 않는다. 화면의 `curve.ts`와 같은 식이어야 한다.
pub(crate) fn spans(points: &[[f64; 2]]) -> impl Iterator<Item = [[f64; 2]; 4]> + '_ {
    let middle = |a: [f64; 2], b: [f64; 2]| [0, 1].map(|k| (a[k] + b[k]) / 2.0);
    (0..points.len() - 1).map(move |i| {
        let (from, to) = (points[i], points[i + 1]);
        let start = i.checked_sub(1).map(|j| control_point(points[j], from, to));
        let end = points.get(i + 2).map(|&p| control_point(p, to, from));
        [
            from,
            start.unwrap_or_else(|| middle(from, end.unwrap_or(to))),
            end.unwrap_or_else(|| middle(to, start.unwrap_or(from))),
            to,
        ]
    })
}

/// `near`에서 `far`로 가는 구간의 `near` 쪽 조절점. `outer`는 반대편 이웃이다.
fn control_point(outer: [f64; 2], near: [f64; 2], far: [f64; 2]) -> [f64; 2] {
    let gap = |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]).sqrt();
    let (a, b) = (gap(outer, near), gap(near, far));
    [0, 1].map(|k| {
        (a * a * far[k] - b * b * outer[k] + (2.0 * a * a + 3.0 * a * b + b * b) * near[k])
            / (3.0 * a * (a + b))
    })
}

/// 제어점을 지나는 곡선의 길이.
pub fn length(control: &[[f64; 2]]) -> f64 {
    smooth(control)
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}
