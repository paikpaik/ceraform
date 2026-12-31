//! 편집 문서, 실행 취소, 형상 계산.

mod document;
mod feet;
mod join;
mod lid;
mod model;
mod mold;
mod photo;
mod pierce;
mod retrace;
mod sculpt;
mod surface;
mod wheel;
mod worksheet;

pub use document::{Document, DocumentView, Edit, Place};
pub use model::{
    build_mesh, coil_view, export_mesh, inspect, tray_view, unfold, Basis, CoilPlan, CoilRowView,
    Inspection, SeamChoice, Size, TrayCell, TrayView,
};

pub use mold::{
    export_mold, mold_mesh, mold_report, MoldOutput, MoldPiece, MoldReport, MoldSection, MoldShape,
};
pub use photo::{draft_from_photo, Known, PhotoDraft, PhotoOptions};
pub use wheel::{
    fit_wheel, keep_wheel_sizes, wheel_drawings, wheel_section, Belly, WheelMeasure, WheelSection,
};

pub use retrace::into_freeform;
pub use sculpt::{check_shape, sculptor, ShapeCheck};
pub use surface::{
    build_glazed, build_surface, check_object, inspect_object, touch_limits, touched_points,
    TouchLimits,
};
pub use worksheet::{making, small_section, Attached, Making, SmallSection};

#[derive(Debug, Clone, PartialEq)]
pub enum AppError {
    Invalid(String),
    ObjectNotFound,
    /// 화면이 알고 있는 문서가 최신이 아님.
    RevisionConflict,
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message),
            Self::ObjectNotFound => f.write_str("객체를 찾을 수 없습니다"),
            Self::RevisionConflict => {
                f.write_str("문서가 이미 바뀌어 편집을 적용하지 못했습니다. 다시 시도해 주세요")
            }
        }
    }
}

impl std::error::Error for AppError {}

impl From<ceramic_domain::Invalid> for AppError {
    fn from(e: ceramic_domain::Invalid) -> Self {
        Self::Invalid(e.0)
    }
}

impl From<ceramic_geometry::GeometryError> for AppError {
    fn from(e: ceramic_geometry::GeometryError) -> Self {
        Self::Invalid(e.to_string())
    }
}
