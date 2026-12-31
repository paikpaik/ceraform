//! 도자기 형상 생성과 메시 검사.
//!
//! 단위는 mm, 좌표계는 오른손 Y-up이며 삼각형은 바깥에서 볼 때 반시계 방향이다.

mod areas;
mod boolean;
mod bowl;
mod bvh;
mod coil;
mod curve;
mod cutaway;
mod drawing;
mod extrude;
mod feet;
mod form;
mod freeform;
mod handle;
mod inside;
mod lid;
mod loft;
mod mesh;
mod mold;
mod plan;
mod polygon;
mod probe;
mod retrace;
mod revolve;
mod sculpt;
mod split;
mod spout;
mod stand;
mod sweep;
mod texture;
mod touch;
mod trace;
mod tray;
mod tray_unfold;
mod unfold;
mod wheel;

pub use areas::{areas, Area};
pub use boolean::{boolean, refine, self_intersects, tidy, BooleanOp, MAX_SCULPT_TRIANGLES};
pub use bowl::{bowl, Bowl};
pub use coil::{coil_vessel, CoilRow, CoilSpec, CoilVessel, Smoothed};
pub use curve::length as curve_length;
pub use cutaway::{cut_through, wall_of, WallSpot};
pub use drawing::{hatch, hatch_all, Align, Drawing, Line, Mark};
pub use extrude::{block, extrude, open_box};
pub use feet::{Feet, FeetForm, LegShape, Notches, Underside};
pub use form::FormPiece;
pub use freeform::{freeform, Edge, Freeform, FreeformSpec};
pub use handle::{handle, Handle, HandleSpec, Section};
pub use inside::{enclosed, water, Water};
pub use lid::{Lid, Opening};
pub use mesh::{MeshDefect, TriangleMesh};
pub use mold::{mold, Master, Mold, MoldOutside, MoldPart, MoldSpec, Recess, MOLD_RADIAL};
pub use plan::Plan;
pub use probe::{Mouth, Probe};
pub use retrace::{retrace, Traced};
pub use revolve::{cup, cylinder, revolve};
pub use sculpt::{thinnest, Brush, Hit, Ray, SculptTool, Sculptor};
pub use split::FormPrint;
pub use spout::{spout, Spout};
pub use stand::{stand, Droop, Stand};
pub use sweep::tube;
pub use texture::{texture, Canvas, Ground, Motif, Pattern, Texture, Textured, STAMP_PIXELS};
pub use touch::{Touch, TouchSpec};
pub use trace::{Photo, Trace};
pub use tray::{Cell, Cut, Dividers, Tray, TrayPlan};
pub use unfold::{unfold_cup, unfold_open_box, Outline, Piece, Seam};
pub use wheel::{wheel, Foot, Lip as WheelLip, Spec as WheelSpec, Wheel};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeometryError {
    /// 0 이하이거나 유한하지 않은 치수.
    InvalidDimension(&'static str),
    /// 원둘레 또는 단면 분할 수가 허용 범위를 벗어남.
    InvalidSegments,
    /// 닫힌 솔리드를 만들 수 없는 단면이나 경로.
    InvalidProfile(&'static str),
    /// 세분화하면 삼각형이 한도를 넘음.
    TooDetailed,
    /// Boolean 엔진이 결과를 만들지 못함.
    BooleanFailed,
    /// 사진에서 기물의 윤곽을 찾지 못한 이유.
    Untraceable(&'static str),
    /// 석고 몰드를 만들 수 없는 이유.
    Unmoldable(&'static str),
    /// 판으로 세울 수 없는 이유.
    Unformable(String),
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDimension(name) => write!(f, "치수가 올바르지 않습니다: {name}"),
            Self::InvalidSegments => write!(f, "분할 수가 허용 범위를 벗어났습니다"),
            Self::InvalidProfile(reason) => write!(f, "단면이 올바르지 않습니다: {reason}"),
            Self::TooDetailed => write!(f, "메시가 너무 촘촘해집니다. 더 거친 간격을 골라 주세요"),
            Self::Untraceable(reason) | Self::Unmoldable(reason) => f.write_str(reason),
            Self::Unformable(reason) => f.write_str(reason),
            Self::BooleanFailed => write!(
                f,
                "파트를 합치거나 빼는 계산에 실패했습니다. 위치를 조금 옮겨 다시 시도해 주세요"
            ),
        }
    }
}

impl std::error::Error for GeometryError {}

pub(crate) const MAX_SEGMENTS: u32 = 4096;

pub(crate) fn positive(value: f64, name: &'static str) -> Result<(), GeometryError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(GeometryError::InvalidDimension(name))
    }
}

pub(crate) fn segments(value: u32) -> Result<(), GeometryError> {
    if (3..=MAX_SEGMENTS).contains(&value) {
        Ok(())
    } else {
        Err(GeometryError::InvalidSegments)
    }
}
