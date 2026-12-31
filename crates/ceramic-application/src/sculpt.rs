//! 조각용 메시 만들기와 형상 점검.

use crate::{build_mesh, AppError};
use ceramic_domain::{Generator, SculptMesh};
use ceramic_geometry::{self as geo, Sculptor, TriangleMesh};
use serde::Serialize;
use uuid::Uuid;

/// 형상을 조각용 메시로 바꾼다. 이미 조각한 형상이면 늘어난 곳만 더 잘게 나눈다.
pub(crate) fn to_sculpted(generator: Generator, detail_mm: f64) -> Result<Generator, AppError> {
    let fine = geo::refine(&build_mesh(&generator)?, detail_mm)?;
    let positions: Vec<_> = fine.positions.iter().map(|p| p.map(|v| v as f32)).collect();
    let mesh = SculptMesh::new(new_id(), &positions, fine.indices);
    check(&mesh)?;
    let source = match generator {
        Generator::Sculpted { source, .. } => source,
        original => Box::new(original),
    };
    Ok(Generator::Sculpted { source, mesh })
}

pub(crate) fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub(crate) fn triangles(mesh: &SculptMesh) -> TriangleMesh {
    TriangleMesh {
        positions: mesh.positions().map(|p| p.map(f64::from)).collect(),
        indices: mesh.indices().to_vec(),
    }
}

/// 조각 메시는 만들거나 파일에서 읽을 때 한 번만 검사한다. 그 뒤로는 바뀌지 않는다.
pub(crate) fn check(mesh: &SculptMesh) -> Result<(), AppError> {
    if mesh.indices().len() > geo::MAX_SCULPT_TRIANGLES {
        return Err(geo::GeometryError::TooDetailed.into());
    }
    let limit = ceramic_domain::MAX_DIMENSION_MM as f32;
    // NaN과 무한대도 여기서 걸러진다.
    let inside = mesh.positions().flatten().all(|v| v.abs() <= limit);
    if !inside {
        return Err(AppError::Invalid("조각이 작업 범위를 벗어났습니다".into()));
    }
    triangles(mesh).validate().map_err(|defect| {
        AppError::Invalid(format!("조각한 형상이 닫혀 있지 않습니다 ({defect:?})"))
    })
}

/// 조각을 시작할 메시.
pub fn sculptor(mesh: &SculptMesh) -> Sculptor {
    Sculptor::new(&triangles(mesh))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeCheck {
    /// 가장 얇은 벽의 완성 두께와 바닥에서 잰 높이.
    pub thinnest_mm: Option<f64>,
    pub thinnest_height_mm: Option<f64>,
    /// 표면이 스스로를 뚫고 지나간다. 부피 계산과 출력이 부정확해진다.
    pub self_intersecting: bool,
    /// 젖은 흙으로 섰을 때의 어림. 벽을 세운 기물이 아니면 `None`.
    pub stand: Option<StandCheck>,
}

/// 몸통의 단면에서 잰 값. 치수는 모두 성형 크기(mm)다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StandCheck {
    pub thickest_mm: f64,
    pub thickest_height_mm: f64,
    /// 입술을 뺀 벽에서 가장 얇은 두께
    pub thinnest_mm: f64,
    pub droop: Option<DroopCheck>,
}

/// 벽이 눕듯이 뻗어 제 무게로 처지기 쉬운 곳.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroopCheck {
    pub height_mm: f64,
    pub reach_mm: f64,
    /// 안으로 오므라드는 어깨. 아니면 바깥으로 벌어진 전이다.
    pub inward: bool,
    /// 1을 넘으면 처지기 쉽다.
    pub load: f64,
}

pub fn check_shape(generator: &Generator) -> Result<ShapeCheck, AppError> {
    check_mesh(&build_mesh(generator)?)
}

pub(crate) fn check_mesh(mesh: &TriangleMesh) -> Result<ShapeCheck, AppError> {
    let thin = geo::thinnest(mesh);
    let floor = mesh.bounds().map_or(0.0, |(lo, _)| lo[1]);
    Ok(ShapeCheck {
        thinnest_mm: thin.map(|t| t.0),
        thinnest_height_mm: thin.map(|t| t.1[1] - floor),
        self_intersecting: geo::self_intersects(mesh)?,
        stand: None,
    })
}
