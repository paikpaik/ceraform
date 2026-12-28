//! 프로젝트 파일에 저장되는 모델. 치수는 모두 소성 후 완성 크기(mm)다.

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_DIMENSION_MM: f64 = 10_000.0;
const MAX_POINTS: usize = 500;
const MAX_NAME_CHARS: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub schema_version: u32,
    pub project_id: String,
    pub name: String,
    pub units: Units,
    pub dimension_basis: DimensionBasis,
    pub clay: Clay,
    pub objects: Vec<SceneObject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Units {
    #[serde(rename = "mm")]
    Millimeters,
}

/// 저장된 치수의 기준. 성형 치수는 저장하지 않고 수축률로 계산한다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DimensionBasis {
    Finished,
}

/// 점토 값. 프로젝트에는 선택한 프리셋의 당시 값을 복사해 둔다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clay {
    pub preset_id: Option<String>,
    pub name: String,
    pub drying_rate: f64,
    pub firing_rate: f64,
    /// 성형할 때의 젖은 점토 밀도.
    pub density_g_per_cm3: f64,
    pub source: ClaySource,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClaySource {
    Example,
    Measured,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneObject {
    pub id: String,
    pub name: String,
    pub transform: Transform,
    pub generator: Generator,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transform {
    pub position: [f64; 3],
    /// `[x, y, z, w]`
    pub rotation_quaternion: [f64; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Generator {
    /// 위에서 본 `[x, z]` 윤곽을 두께만큼 올린 판.
    Extrusion {
        outline: Vec<[f64; 2]>,
        thickness_mm: f64,
    },
    /// `wall_mm`이 있으면 위가 열린 상자, 없으면 속이 찬 블록.
    Box {
        width_mm: f64,
        depth_mm: f64,
        height_mm: f64,
        wall_mm: Option<f64>,
    },
    /// `wall_mm`이 있으면 위가 열린 원통, 없으면 속이 찬 원기둥.
    Cylinder {
        diameter_mm: f64,
        height_mm: f64,
        wall_mm: Option<f64>,
    },
    /// `[x, y]` 경로를 따라가는 타원 단면 손잡이.
    Sweep {
        path: Vec<[f64; 2]>,
        width_mm: f64,
        thickness_mm: f64,
    },
    /// 판 바닥 위에 벽 중심선 `[반지름, 높이]`를 따라 코일을 쌓은 기물.
    Coil {
        path: Vec<[f64; 2]>,
        coil_mm: f64,
        base_mm: f64,
        /// 코일 자국을 매끈하게 다듬었는지 여부.
        smoothed: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Invalid(pub String);

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Invalid {}

fn ensure(ok: bool, message: &str) -> Result<(), Invalid> {
    if ok {
        Ok(())
    } else {
        Err(Invalid(message.into()))
    }
}

pub fn validate_name(name: &str) -> Result<(), Invalid> {
    ensure(
        !name.trim().is_empty() && name.chars().count() <= MAX_NAME_CHARS,
        "이름은 1자 이상 100자 이하여야 합니다",
    )
}

impl Clay {
    pub fn example() -> Self {
        Self {
            preset_id: None,
            name: "예시 점토".into(),
            drying_rate: 0.05,
            firing_rate: 0.07,
            density_g_per_cm3: 1.8,
            source: ClaySource::Example,
        }
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        let rate = |r: f64| (0.0..1.0).contains(&r);
        ensure(
            rate(self.drying_rate) && rate(self.firing_rate),
            "수축률은 0% 이상 100% 미만이어야 합니다",
        )?;
        ensure(
            self.density_g_per_cm3 > 0.0 && self.density_g_per_cm3 <= 10.0,
            "점토 밀도는 0보다 크고 10 g/cm³ 이하여야 합니다",
        )
    }

    pub fn total_shrinkage(&self) -> f64 {
        1.0 - (1.0 - self.drying_rate) * (1.0 - self.firing_rate)
    }

    /// 완성 치수에 곱하면 성형 치수가 되는 배율.
    pub fn forming_scale(&self) -> f64 {
        1.0 / (1.0 - self.total_shrinkage())
    }
}

impl Transform {
    pub fn validate(&self) -> Result<(), Invalid> {
        ensure(
            self.position.iter().all(|v| v.abs() <= MAX_DIMENSION_MM),
            "위치가 작업 범위를 벗어났습니다",
        )?;
        let norm: f64 = self.rotation_quaternion.iter().map(|v| v * v).sum();
        ensure((norm - 1.0).abs() < 1e-3, "회전 값이 올바르지 않습니다")
    }

    pub fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let norm = self.rotation_quaternion.iter().map(|v| v * v).sum::<f64>();
        let [x, y, z, w] = self.rotation_quaternion.map(|v| v / norm.sqrt());
        // p + 2w(q×p) + 2q×(q×p)
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let q = [x, y, z];
        let t = cross(q, p).map(|v| 2.0 * v);
        let u = cross(q, t);
        [0, 1, 2].map(|i| p[i] + w * t[i] + u[i] + self.position[i])
    }
}

impl Generator {
    /// 크기 한도를 검사한다. 형상으로 성립하는지는 기하 엔진이 판단한다.
    pub fn validate(&self) -> Result<(), Invalid> {
        let (points, sizes): (&[[f64; 2]], Vec<f64>) = match self {
            Self::Extrusion {
                outline,
                thickness_mm,
            } => (outline, vec![*thickness_mm]),
            Self::Box {
                width_mm,
                depth_mm,
                height_mm,
                wall_mm,
            } => (
                &[],
                [Some(*width_mm), Some(*depth_mm), Some(*height_mm), *wall_mm]
                    .into_iter()
                    .flatten()
                    .collect(),
            ),
            Self::Cylinder {
                diameter_mm,
                height_mm,
                wall_mm,
            } => (
                &[],
                [Some(*diameter_mm), Some(*height_mm), *wall_mm]
                    .into_iter()
                    .flatten()
                    .collect(),
            ),
            Self::Sweep {
                path,
                width_mm,
                thickness_mm,
            } => (path, vec![*width_mm, *thickness_mm]),
            Self::Coil {
                path,
                coil_mm,
                base_mm,
                ..
            } => (path, vec![*coil_mm, *base_mm]),
        };
        ensure(points.len() <= MAX_POINTS, "점은 500개까지 쓸 수 있습니다")?;
        ensure(
            points.iter().flatten().all(|v| v.abs() <= MAX_DIMENSION_MM),
            "점이 작업 범위를 벗어났습니다",
        )?;
        ensure(
            sizes.iter().all(|&v| v > 0.0 && v <= MAX_DIMENSION_MM),
            "치수는 0보다 크고 10,000mm 이하여야 합니다",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinkage_matches_spec_example() {
        let clay = Clay {
            drying_rate: 0.0,
            firing_rate: 0.12,
            ..Clay::example()
        };
        assert!((100.0 * clay.forming_scale() - 113.636).abs() < 1e-3);
        // 건조와 소성은 더하지 않고 차례로 적용한다.
        assert!((Clay::example().total_shrinkage() - 0.1165).abs() < 1e-12);
    }

    #[test]
    fn rejects_out_of_range_clay() {
        for (drying_rate, density_g_per_cm3) in
            [(1.0, 1.8), (-0.1, 1.8), (f64::NAN, 1.8), (0.05, 0.0)]
        {
            let clay = Clay {
                drying_rate,
                density_g_per_cm3,
                ..Clay::example()
            };
            assert!(clay.validate().is_err());
        }
    }

    #[test]
    fn transform_rotates_then_translates() {
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let transform = Transform {
            position: [10.0, 0.0, 0.0],
            rotation_quaternion: [0.0, half, 0.0, half], // Y축 90도
        };
        let p = transform.apply([1.0, 2.0, 0.0]);
        for (actual, expected) in p.iter().zip([10.0, 2.0, -1.0]) {
            assert!((actual - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn generator_uses_documented_json_shape() {
        let json = r#"{"type":"cylinder","diameterMm":80.0,"heightMm":90.0,"wallMm":4.0}"#;
        let generator: Generator = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&generator).unwrap(), json);
    }
}
