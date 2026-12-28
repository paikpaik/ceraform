use crate::AppError;
use ceramic_domain::{Clay, Generator, SceneObject};
use ceramic_geometry as geo;
use ceramic_geometry::TriangleMesh;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const RADIAL_SEGMENTS: u32 = 128;

/// 생성 파라미터로 완성 크기 메시를 만든다. 결과는 항상 닫힌 솔리드다.
pub fn build_mesh(generator: &Generator) -> Result<TriangleMesh, AppError> {
    generator.validate()?;
    let mesh = match generator {
        Generator::Extrusion {
            outline,
            thickness_mm,
        } => geo::extrude(outline, *thickness_mm),
        &Generator::Box {
            width_mm,
            depth_mm,
            height_mm,
            wall_mm: None,
        } => geo::block(width_mm, depth_mm, height_mm),
        &Generator::Box {
            width_mm,
            depth_mm,
            height_mm,
            wall_mm: Some(wall),
        } => geo::open_box(width_mm, depth_mm, height_mm, wall),
        &Generator::Cylinder {
            diameter_mm,
            height_mm,
            wall_mm: None,
        } => geo::cylinder(diameter_mm / 2.0, height_mm, RADIAL_SEGMENTS, 1),
        &Generator::Cylinder {
            diameter_mm,
            height_mm,
            wall_mm: Some(wall),
        } => geo::cup(diameter_mm / 2.0, height_mm, wall, RADIAL_SEGMENTS),
        Generator::Sweep {
            path,
            width_mm,
            thickness_mm,
        } => geo::handle(path, *width_mm, *thickness_mm),
    }?;
    mesh.validate().map_err(|defect| {
        AppError::Invalid(format!("닫힌 형상을 만들 수 없습니다 ({defect:?})"))
    })?;
    Ok(mesh)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    /// 소성 후 완성 크기.
    Finished,
    /// 수축을 보정한 성형 크기.
    Forming,
}

/// 객체 자신의 축 기준 크기(mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub finished: Size,
    pub forming: Size,
    pub finished_volume_cm3: f64,
    pub forming_volume_cm3: f64,
    /// 성형에 필요한 젖은 점토 질량.
    pub clay_mass_g: f64,
    /// 가득 채웠을 때의 완성 용량. 담을 수 없는 형상이면 `None`.
    pub capacity_ml: Option<f64>,
}

pub fn inspect(generator: &Generator, clay: &Clay) -> Result<Inspection, AppError> {
    let mesh = build_mesh(generator)?;
    let (lo, hi) = mesh.bounds().expect("검증된 메시는 비어 있지 않다");
    let k = clay.forming_scale();
    let size = |scale: f64| Size {
        width: (hi[0] - lo[0]) * scale,
        height: (hi[1] - lo[1]) * scale,
        depth: (hi[2] - lo[2]) * scale,
    };
    let finished_volume_cm3 = mesh.volume() / 1000.0;
    let forming_volume_cm3 = finished_volume_cm3 * k.powi(3);
    let capacity_mm3 = match *generator {
        Generator::Box {
            width_mm,
            depth_mm,
            height_mm,
            wall_mm: Some(wall),
        } => Some((width_mm - 2.0 * wall) * (depth_mm - 2.0 * wall) * (height_mm - wall)),
        Generator::Cylinder {
            diameter_mm,
            height_mm,
            wall_mm: Some(wall),
        } => Some(PI * (diameter_mm / 2.0 - wall).powi(2) * (height_mm - wall)),
        _ => None,
    };
    Ok(Inspection {
        finished: size(1.0),
        forming: size(k),
        finished_volume_cm3,
        forming_volume_cm3,
        clay_mass_g: forming_volume_cm3 * clay.density_g_per_cm3,
        capacity_ml: capacity_mm3.map(|v| v / 1000.0),
    })
}

/// 배치와 치수 기준을 적용한 출력용 메시.
///
/// 3D 프린터 프로그램의 관례에 맞춰 Z축이 위를 향하도록 바꾼다. 파트끼리의 상대 위치는 유지된다.
pub fn export_mesh(
    object: &SceneObject,
    basis: Basis,
    clay: &Clay,
) -> Result<TriangleMesh, AppError> {
    let mut mesh = build_mesh(&object.generator)?;
    let scale = match basis {
        Basis::Finished => 1.0,
        Basis::Forming => clay.forming_scale(),
    };
    for p in &mut mesh.positions {
        let [x, y, z] = object.transform.apply(*p).map(|v| v * scale);
        *p = [x, -z, y];
    }
    mesh.validate()
        .map_err(|defect| AppError::Invalid(format!("출력 검증에 실패했습니다 ({defect:?})")))?;
    Ok(mesh)
}
