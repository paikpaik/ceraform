//! 프로젝트 파일에 저장되는 모델. 치수는 모두 소성 후 완성 크기(mm)다.

mod glaze;
mod mold;
mod photo;
mod sculpt;
mod texture;
mod touch;

pub use glaze::{
    Atmosphere, Coat, CoatArea, Cooling, Firing, Glaze, Ingredient, Layer, Look, Makeup, Material,
    Recipe, Sample, MAX_COATS,
};
pub use mold::{Mold, MoldOutside};
pub use photo::{Photo, PhotoImage};
pub use sculpt::SculptMesh;
pub use texture::{Motif, Pattern, Texture, TextureLay, TextureSide, MAX_TEXTURES, STAMP_PIXELS};
pub use touch::Touch;

use serde::{Deserialize, Serialize};

/// 2: 조각 메시 추가. 3: 볼, 물대, 뚜껑 추가. 4: 물레 추가. 5: 물레에 사진 추가. 6: 유약과 소성 색 추가. 7: 유약 배합, 소성, 점토 열팽창 추가. 8: 석고 몰드 추가. 9: 판 기물 추가. 10: 손잡이 단면 추가. 11: 표면 문양 추가. 12: 붙이는 굽과 다리 추가. 13: 코일의 바닥 모양과 줄마다 굵기 추가. 14: 코일 자국을 다듬는 면 추가. 15: 자유형 기물 추가. 16: 자유형의 날 추가. 17: 손맛과 손자국 추가. 앞 버전과 겹치는 부분은 같은 형식이다.
pub const SCHEMA_VERSION: u32 = 18;

const MAX_LEAN_DEG: f64 = 60.0;
const MAX_SIDES: u32 = 24;
const MAX_CUTS: usize = 8;
const MAX_FEET: u32 = 24;
const MAX_COILS: u32 = 100;
pub const MAX_DIMENSION_MM: f64 = 10_000.0;
const MAX_POINTS: usize = 500;
const MAX_RINGS: usize = 16;
const MAX_RING_POINTS: usize = 32;
const MAX_NAME_CHARS: usize = 100;
const MAX_PARTS: usize = 50;
const MAX_NESTING: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub schema_version: u32,
    pub project_id: String,
    pub name: String,
    pub units: Units,
    pub dimension_basis: DimensionBasis,
    pub clay: Clay,
    #[serde(default = "Firing::example")]
    pub firing: Firing,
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
    /// 유약 없이 구운 색 `#rrggbb`
    #[serde(default = "example_color")]
    pub fired_color: String,
    /// 열팽창 계수(×10⁻⁶/K, 20–400℃). 유약과 견주어 빙렬을 짐작한다.
    #[serde(default = "example_expansion")]
    pub expansion: f64,
    pub source: ClaySource,
}

fn example_color() -> String {
    "#c79a78".into()
}

/// 백색 스톤웨어의 값
fn example_expansion() -> f64 {
    6.64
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
    /// 먼저 입힌 것부터. 뒤의 것이 위에 덮인다.
    #[serde(default)]
    pub coats: Vec<Coat>,
    /// 이 객체만 따로 굽는 소성. 없으면 프로젝트의 소성을 따른다.
    #[serde(default)]
    pub firing: Option<Firing>,
    /// 이 기물을 떠내는 석고 몰드
    #[serde(default)]
    pub mold: Option<Mold>,
    /// 몸통 표면에 차례로 새기는 문양
    #[serde(default)]
    pub textures: Vec<Texture>,
    /// 기물 전체에 주는 손맛
    #[serde(default)]
    pub touch: Option<Touch>,
}

impl SceneObject {
    /// 형상을 뺀 나머지 값을 검사한다.
    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        self.transform.validate()?;
        self.firing.as_ref().map_or(Ok(()), Firing::validate)?;
        self.mold.as_ref().map_or(Ok(()), Mold::validate)?;
        texture::validate_textures(&self.textures)?;
        self.touch.as_ref().map_or(Ok(()), Touch::validate)?;
        glaze::validate_coats(&self.coats)
    }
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
    /// 판을 잘라 세운 기물. 바닥 모양을 고르고 벽을 기울이고 칸막이로 나눈다.
    Tray {
        /// 입구 바깥 둘레
        plan: Plan,
        height_mm: f64,
        /// 벽이 위로 갈수록 바깥으로 벌어지는 각도. 음수면 오므라든다.
        lean_deg: f64,
        /// 벽에 직각으로 잰 두께
        wall_mm: f64,
        floor_mm: f64,
        /// 입구를 둥글리는 반지름
        lip_mm: f64,
        /// 안쪽 바닥과 벽 사이를 둥글리는 반지름
        fillet_mm: f64,
        /// 바깥 밑 모서리를 둥글리는 반지름
        edge_mm: f64,
        dividers: Option<Dividers>,
    },
    /// `[x, y]` 경로를 따라가는 손잡이. 폭과 두께는 경로의 시작에서 잰다.
    Sweep {
        path: Vec<[f64; 2]>,
        width_mm: f64,
        thickness_mm: f64,
        /// 경로 끝의 크기. 없으면 시작과 같다.
        #[serde(default)]
        end: Option<HandleEnd>,
        #[serde(default)]
        section: HandleSection,
        /// 기물에 붙는 자리를 벽과 이어 둥글리는 반지름
        #[serde(default)]
        flare_mm: f64,
    },
    /// 판 바닥 위에 벽 중심선 `[반지름, 높이]`를 따라 코일을 쌓은 기물.
    Coil {
        /// 첫 줄의 중심이 지나는 둘레. 없으면 둥글다. 있으면 `path`의 반지름은 첫 점에서 안팎으로 옮긴 거리로만 쓰인다.
        #[serde(default)]
        plan: Option<Plan>,
        path: Vec<[f64; 2]>,
        /// 첫 줄의 굵기
        coil_mm: f64,
        /// 맨 윗줄의 굵기. 사이의 줄은 고르게 바뀐다. 없으면 모두 같다.
        #[serde(default)]
        tip_mm: Option<f64>,
        /// 굵기를 따로 정한 줄
        #[serde(default)]
        rows: Vec<CoilRow>,
        base_mm: f64,
        smoothed: Smoothing,
    },
    /// 고리마다 놓인 점을 매끈하게 지나는 겉면에서 두께만큼 들어간 기물. 둥글지 않아도 된다.
    Freeform {
        /// 바닥에서 입구까지의 고리마다 겉면이 지나는 점 `[x, y, z]`.
        ///
        /// 점은 위에서 볼 때 +X에서 시작해 반시계 방향으로 놓이고, 고리마다 개수가 같다. 맨 아래 고리는 y=0이다.
        rings: Vec<Vec<[f64; 3]>>,
        /// 벽에 직각으로 잰 바닥 쪽 두께
        wall_mm: f64,
        /// 입구 쪽 두께. 사이는 고르게 바뀐다. 없으면 `wall_mm`과 같다.
        #[serde(default)]
        rim_mm: Option<f64>,
        floor_mm: f64,
        /// 안쪽 바닥과 벽 사이를 둥글리는 크기
        corner_mm: f64,
        /// 날을 세운 점. 나머지는 매끈하게 지난다.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edges: Vec<PointEdge>,
    },
    /// 둥근 바닥에서 벽이 이어지는 볼. `foot_mm`은 바닥에 닿는 평평한 부분의 지름이며 0이면 끝까지 둥글다.
    Bowl {
        diameter_mm: f64,
        height_mm: f64,
        foot_mm: f64,
        wall_mm: f64,
    },
    /// 바깥 선과 두께로 만드는 물레 기물. 점은 모두 `[반지름, 높이]`다.
    Wheel {
        /// 바닥에서 입구까지 바깥 선이 지나는 점. 굽을 깎기 전의 모양이다.
        outer: Vec<[f64; 2]>,
        /// 직접 고친 안쪽 선. 안쪽 바닥에서 입구까지. 없으면 `wall_mm`과 `floor_mm`으로 만든다.
        inner: Option<Vec<[f64; 2]>>,
        wall_mm: f64,
        /// 가운데 바닥 두께. 굽이 있으면 굽 안쪽 천장에서 잰다.
        floor_mm: f64,
        /// 안쪽 바닥과 벽 사이를 둥글리는 크기
        corner_mm: f64,
        foot: Option<Foot>,
        lip: Lip,
        /// 단면을 따온 사진. 형상에는 영향을 주지 않는다.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        photo: Option<Photo>,
    },
    /// `[x, y]` 경로를 따라 굵기가 변하는 속 빈 물대. 지름은 바깥에서 잰 뿌리와 끝의 값이다.
    ///
    /// 기물에 합치면 벽까지 물길을 낸다. `strainer_mm`이 있으면 벽에 그 지름의 거름망 구멍만 낸다.
    Spout {
        path: Vec<[f64; 2]>,
        base_mm: f64,
        tip_mm: f64,
        wall_mm: f64,
        strainer_mm: Option<f64>,
    },
    /// 입구 위에 얹고 턱을 안쪽으로 끼우는 뚜껑. 입구 높이가 y=0이다.
    Lid {
        opening: Opening,
        /// 입구 안쪽에서 바깥으로 덮는 폭
        overhang_mm: f64,
        thickness_mm: f64,
        /// 안쪽으로 들어가는 턱의 깊이
        flange_mm: f64,
        /// 턱과 입구 사이의 한쪽 틈
        clearance_mm: f64,
        /// 꼭지 지름
        knob_mm: Option<f64>,
    },
    /// 기물 밑에 붙이는 굽이나 다리. 기물에 합치면 그 바닥을 재서 맞춘다.
    ///
    /// 기물의 바닥이 y=0이고 땅은 `height_mm` 아래에 있다.
    Feet {
        /// 붙을 바닥의 둘레. 기물에 붙어 있는 동안에는 비워 두고, 떼어 낼 때 잰 값을 채운다.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan: Option<Plan>,
        form: FeetForm,
        height_mm: f64,
        /// 바닥 둘레에서 안으로 들인 거리. 음수면 밖으로 내민다.
        inset_mm: f64,
        /// 아래로 갈수록 바깥으로 벌어지는 각도
        lean_deg: f64,
        /// 기물과 만나는 자리를 둥글리는 반지름
        flare_mm: f64,
        /// 다리나 따낸 자리를 둘레를 따라 돌리는 각도
        turn_deg: f64,
    },
    /// 여러 파트를 하나로 합치거나 첫 파트에서 나머지를 뺀 형상. 원본 파트를 그대로 담아 둔다.
    Boolean {
        operation: BooleanOperation,
        /// 합칠 때 첫 파트의 안쪽 공간으로 튀어나온 다른 파트를 잘라낸다.
        trim_inside: bool,
        parts: Vec<Part>,
    },
    /// 손으로 빚은 메시. 조각 전의 형상을 함께 보관해 처음으로 되돌릴 수 있게 한다.
    Sculpted {
        source: Box<Generator>,
        mesh: SculptMesh,
    },
}

/// 자유형의 한 점에 세운 날. 0은 매끈하고 1은 완전히 꺾인다. 옆 점으로 가며 사라진다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PointEdge {
    /// 바닥에서부터 0으로 센 고리
    pub ring: usize,
    pub point: usize,
    /// 고리를 따라가는 가로 날
    #[serde(default)]
    pub level: f64,
    /// 세로줄을 따라가는 세로 날
    #[serde(default)]
    pub upright: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandleEnd {
    pub width_mm: f64,
    pub thickness_mm: f64,
}

/// 손잡이를 자른 면의 모양.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HandleSection {
    #[default]
    Oval,
    Strap,
    /// 바깥 면 가운데가 오목한 띠
    Groove,
    /// 안쪽은 평평하고 바깥은 둥근 모양
    Half,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FeetForm {
    /// 둘레를 따라 두른 굽
    Ring {
        width_mm: f64,
        notches: Option<Notches>,
    },
    Legs {
        shape: LegShape,
        count: u32,
        /// 기물에 붙는 쪽의 굵기. 판이면 폭이다.
        width_mm: f64,
        /// 땅에 닿는 쪽의 굵기나 폭. 공에는 쓰지 않는다.
        tip_mm: f64,
        /// 판의 두께
        thickness_mm: f64,
    },
}

/// 굽의 땅 쪽을 따낸 자리. 둘레에 고르게 놓인다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notches {
    pub count: u32,
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LegShape {
    /// 둥근 기둥
    Round,
    /// 둘레를 따라 놓인 납작한 판
    Slab,
    /// 눌러 붙인 공
    Ball,
}

/// 코일 자국을 매끈하게 다듬은 면. 버전 13까지는 안팎을 함께 다듬었는지만 참과 거짓으로 적었다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "SmoothingValue")]
pub enum Smoothing {
    None,
    Outside,
    Inside,
    Both,
}

impl Smoothing {
    pub fn outside(self) -> bool {
        matches!(self, Self::Outside | Self::Both)
    }

    pub fn inside(self) -> bool {
        matches!(self, Self::Inside | Self::Both)
    }
}

#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "smoothed는 none, outside, inside, both 가운데 하나여야 합니다"
)]
enum SmoothingValue {
    Together(bool),
    Side(SmoothingSide),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum SmoothingSide {
    None,
    Outside,
    Inside,
    Both,
}

impl From<SmoothingValue> for Smoothing {
    fn from(value: SmoothingValue) -> Self {
        match value {
            SmoothingValue::Together(false) | SmoothingValue::Side(SmoothingSide::None) => {
                Self::None
            }
            SmoothingValue::Together(true) | SmoothingValue::Side(SmoothingSide::Both) => {
                Self::Both
            }
            SmoothingValue::Side(SmoothingSide::Outside) => Self::Outside,
            SmoothingValue::Side(SmoothingSide::Inside) => Self::Inside,
        }
    }
}

/// 굵기를 따로 정한 코일 한 줄. 기물이 낮아져 없어진 줄의 값은 쓰지 않고 남겨 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoilRow {
    /// 아래에서부터 1로 센 번호
    pub row: u32,
    pub coil_mm: f64,
}

/// 위에서 본 판 기물의 둘레. `corner_mm`은 모서리를 둥글리는 반지름이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Plan {
    /// 지름은 마주 보는 변 사이, 면 수가 홀수면 가운데에서 변까지의 두 배로 잰다.
    Polygon {
        sides: u32,
        diameter_mm: f64,
        corner_mm: f64,
    },
    Rectangle {
        width_mm: f64,
        depth_mm: f64,
        corner_mm: f64,
    },
    Ellipse {
        width_mm: f64,
        depth_mm: f64,
    },
    /// 직접 그린 `[x, z]` 윤곽
    Drawn {
        outline: Vec<[f64; 2]>,
        corner_mm: f64,
    },
}

/// 판 기물을 칸으로 나누는 칸막이.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dividers {
    /// 바닥 밑에서 칸막이 윗면까지
    pub height_mm: f64,
    pub thickness_mm: f64,
    /// 위에서 볼 때 칸의 구석을 둥글리는 반지름
    pub corner_mm: f64,
    /// 앞에서부터 차례로 나눈다.
    pub cuts: Vec<Cut>,
}

/// 칸 하나를 둘로 나눈다. 뒤쪽이나 왼쪽 칸이 번호를 지키고 나머지가 새 번호를 받는다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cut {
    /// 0부터 센 칸 번호
    pub cell: usize,
    /// 0이면 좌우로, 90이면 앞뒤로 뻗는다.
    pub angle_deg: f64,
    /// 가운데에서 떨어진 거리. 앞쪽이나 오른쪽이 양수다.
    pub at_mm: f64,
}

/// 깎아서 만드는 굽.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Foot {
    /// 바닥에 닿는 고리의 바깥지름
    pub diameter_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lip {
    /// 0이면 평평하고 1이면 반원이다.
    pub roundness: f64,
    /// 윗면의 기울기. 양수면 안쪽이 높다. 안쪽 선을 직접 고치면 두 선의 끝점이 기울기를 정한다.
    pub tilt_deg: f64,
}

/// 뚜껑을 끼울 입구의 안쪽 크기.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Opening {
    Round { diameter_mm: f64 },
    Rectangle { width_mm: f64, depth_mm: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BooleanOperation {
    Union,
    Difference,
}

/// 합친 형상 안에 보존한 원본 파트. 배치는 합친 객체를 기준으로 한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub name: String,
    pub transform: Transform,
    pub generator: Generator,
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

fn check_points(points: &[[f64; 2]]) -> Result<(), Invalid> {
    ensure(points.len() <= MAX_POINTS, "점은 500개까지 쓸 수 있습니다")?;
    ensure(
        points.iter().flatten().all(|v| v.abs() <= MAX_DIMENSION_MM),
        "점이 작업 범위를 벗어났습니다",
    )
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
            fired_color: example_color(),
            expansion: example_expansion(),
            source: ClaySource::Example,
        }
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        validate_name(&self.name)?;
        glaze::validate_color(&self.fired_color)?;
        ensure(
            (1.0..=15.0).contains(&self.expansion),
            "점토의 열팽창 계수는 1에서 15 사이여야 합니다",
        )?;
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

    pub const IDENTITY: Self = Self {
        position: [0.0; 3],
        rotation_quaternion: [0.0, 0.0, 0.0, 1.0],
    };

    fn unit_quaternion(&self) -> [f64; 4] {
        let norm = self.rotation_quaternion.iter().map(|v| v * v).sum::<f64>();
        self.rotation_quaternion.map(|v| v / norm.sqrt())
    }

    /// `inner`를 먼저 적용한 뒤 이 변환을 적용하는 변환.
    pub fn compose(&self, inner: &Self) -> Self {
        let [ax, ay, az, aw] = self.unit_quaternion();
        let [bx, by, bz, bw] = inner.unit_quaternion();
        Self {
            position: self.apply(inner.position),
            rotation_quaternion: [
                aw * bx + ax * bw + ay * bz - az * by,
                aw * by - ax * bz + ay * bw + az * bx,
                aw * bz + ax * by - ay * bx + az * bw,
                aw * bw - ax * bx - ay * by - az * bz,
            ],
        }
    }

    pub fn inverse(&self) -> Self {
        let [x, y, z, w] = self.unit_quaternion();
        let rotation = Self {
            position: [0.0; 3],
            rotation_quaternion: [-x, -y, -z, w],
        };
        Self {
            position: rotation.apply(self.position.map(|v| -v)),
            ..rotation
        }
    }

    pub fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, y, z, w] = self.unit_quaternion();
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

impl Plan {
    /// `(점, 모서리 둥글기, 치수)`
    #[allow(clippy::type_complexity)]
    fn measures(&self) -> Result<(&[[f64; 2]], f64, Vec<f64>), Invalid> {
        Ok(match self {
            Self::Polygon {
                sides,
                diameter_mm,
                corner_mm,
            } => {
                ensure(
                    (3..=MAX_SIDES).contains(sides),
                    "면 수는 3에서 24 사이여야 합니다",
                )?;
                (&[], *corner_mm, vec![*diameter_mm])
            }
            Self::Rectangle {
                width_mm,
                depth_mm,
                corner_mm,
            } => (&[], *corner_mm, vec![*width_mm, *depth_mm]),
            Self::Ellipse { width_mm, depth_mm } => (&[], 0.0, vec![*width_mm, *depth_mm]),
            Self::Drawn { outline, corner_mm } => {
                ensure(outline.len() >= 3, "윤곽 점이 3개 이상 필요합니다")?;
                (outline, *corner_mm, Vec::new())
            }
        })
    }
}

impl Generator {
    /// 이 형상과 안에 든 형상이 쓰는 조각 메시를 모두 모은다.
    pub fn sculpts(&self) -> Vec<&SculptMesh> {
        match self {
            Self::Sculpted { source, mesh } => {
                let mut all = source.sculpts();
                all.push(mesh);
                all
            }
            Self::Boolean { parts, .. } => {
                parts.iter().flat_map(|p| p.generator.sculpts()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// 이 형상과 안에 든 형상이 쓰는 사진을 모두 모은다.
    pub fn photos(&self) -> Vec<&PhotoImage> {
        match self {
            Self::Wheel { photo, .. } => photo.iter().map(|p| &p.image).collect(),
            Self::Sculpted { source, .. } => source.photos(),
            Self::Boolean { parts, .. } => {
                parts.iter().flat_map(|p| p.generator.photos()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// 크기 한도를 검사한다. 형상으로 성립하는지는 기하 엔진이 판단한다.
    pub fn validate(&self) -> Result<(), Invalid> {
        self.validate_nested(0)
    }

    fn validate_nested(&self, depth: usize) -> Result<(), Invalid> {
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
            Self::Tray {
                plan,
                height_mm,
                lean_deg,
                wall_mm,
                floor_mm,
                lip_mm,
                fillet_mm,
                edge_mm,
                dividers,
            } => {
                ensure(
                    (-MAX_LEAN_DEG..=MAX_LEAN_DEG).contains(lean_deg),
                    "벽 기울기는 -60도에서 60도 사이여야 합니다",
                )?;
                let (points, corner, mut sizes) = plan.measures()?;
                let mut rounds = vec![corner, *lip_mm, *fillet_mm, *edge_mm];
                sizes.extend([*height_mm, *wall_mm, *floor_mm]);
                if let Some(dividers) = dividers {
                    ensure(
                        dividers.cuts.len() <= MAX_CUTS,
                        "칸막이는 8개까지 세울 수 있습니다",
                    )?;
                    ensure(
                        dividers
                            .cuts
                            .iter()
                            .flat_map(|c| [c.angle_deg, c.at_mm])
                            .all(|v| v.abs() <= MAX_DIMENSION_MM),
                        "칸막이 자리가 올바르지 않습니다",
                    )?;
                    sizes.extend([dividers.height_mm, dividers.thickness_mm]);
                    rounds.push(dividers.corner_mm);
                }
                ensure(
                    rounds.iter().all(|r| (0.0..=MAX_DIMENSION_MM).contains(r)),
                    "둥글기는 0 이상이어야 합니다",
                )?;
                (points, sizes)
            }
            Self::Sweep {
                path,
                width_mm,
                thickness_mm,
                end,
                flare_mm,
                ..
            } => {
                ensure(
                    (0.0..=MAX_DIMENSION_MM).contains(flare_mm),
                    "붙는 자리 퍼짐은 0 이상이어야 합니다",
                )?;
                let mut sizes = vec![*width_mm, *thickness_mm];
                sizes.extend(end.iter().flat_map(|e| [e.width_mm, e.thickness_mm]));
                (path, sizes)
            }
            Self::Coil {
                plan,
                path,
                coil_mm,
                tip_mm,
                rows,
                base_mm,
                ..
            } => {
                let mut sizes = vec![*coil_mm, *base_mm];
                sizes.extend(*tip_mm);
                sizes.extend(rows.iter().map(|r| r.coil_mm));
                let mut numbers: Vec<_> = rows.iter().map(|r| r.row).collect();
                numbers.sort_unstable();
                ensure(
                    numbers.iter().all(|n| (1..=MAX_COILS).contains(n))
                        && numbers.windows(2).all(|w| w[0] != w[1]),
                    "굵기를 따로 정할 줄은 1에서 100 사이의 서로 다른 번호여야 합니다",
                )?;
                if let Some(plan) = plan {
                    let (points, corner, plan_sizes) = plan.measures()?;
                    check_points(points)?;
                    ensure(
                        (0.0..=MAX_DIMENSION_MM).contains(&corner),
                        "둥글기는 0 이상이어야 합니다",
                    )?;
                    sizes.extend(plan_sizes);
                }
                (path, sizes)
            }
            Self::Freeform {
                rings,
                wall_mm,
                rim_mm,
                floor_mm,
                corner_mm,
                edges,
            } => {
                ensure(
                    edges.iter().enumerate().all(|(i, e)| {
                        rings.get(e.ring).is_some_and(|r| e.point < r.len())
                            && [e.level, e.upright].iter().all(|v| (0.0..=1.0).contains(v))
                            && edges[..i]
                                .iter()
                                .all(|o| (o.ring, o.point) != (e.ring, e.point))
                    }),
                    "날은 있는 점마다 한 번, 0에서 1 사이로 세울 수 있습니다",
                )?;
                ensure(
                    (2..=MAX_RINGS).contains(&rings.len())
                        && rings.iter().all(|r| r.len() <= MAX_RING_POINTS),
                    "고리는 2개에서 16개, 고리마다 점은 32개까지 놓을 수 있습니다",
                )?;
                ensure(
                    rings
                        .iter()
                        .flatten()
                        .flatten()
                        .all(|v| v.abs() <= MAX_DIMENSION_MM),
                    "점의 자리가 올바르지 않습니다",
                )?;
                ensure(
                    (0.0..=MAX_DIMENSION_MM).contains(corner_mm),
                    "안쪽 바닥 둥글기는 0 이상이어야 합니다",
                )?;
                let mut sizes = vec![*wall_mm, *floor_mm];
                sizes.extend(*rim_mm);
                (&[], sizes)
            }
            Self::Bowl {
                diameter_mm,
                height_mm,
                foot_mm,
                wall_mm,
            } => {
                ensure(*foot_mm >= 0.0, "바닥 지름은 0 이상이어야 합니다")?;
                (&[], vec![*diameter_mm, *height_mm, *wall_mm])
            }
            Self::Wheel {
                outer,
                inner,
                wall_mm,
                floor_mm,
                corner_mm,
                foot,
                photo,
                ..
            } => {
                photo.as_ref().map_or(Ok(()), Photo::validate)?;
                ensure(
                    (0.0..=MAX_DIMENSION_MM).contains(corner_mm),
                    "안쪽 바닥 둥글기는 0 이상이어야 합니다",
                )?;
                if let Some(points) = inner {
                    check_points(points)?;
                }
                let mut sizes = vec![*wall_mm, *floor_mm];
                sizes.extend(
                    foot.iter()
                        .flat_map(|f| [f.diameter_mm, f.width_mm, f.height_mm]),
                );
                (outer, sizes)
            }
            Self::Spout {
                path,
                base_mm,
                tip_mm,
                wall_mm,
                strainer_mm,
            } => (
                path,
                [Some(*base_mm), Some(*tip_mm), Some(*wall_mm), *strainer_mm]
                    .into_iter()
                    .flatten()
                    .collect(),
            ),
            Self::Lid {
                opening,
                overhang_mm,
                thickness_mm,
                flange_mm,
                clearance_mm,
                knob_mm,
            } => {
                ensure(*clearance_mm >= 0.0, "뚜껑의 틈은 0 이상이어야 합니다")?;
                let [w, d] = match *opening {
                    Opening::Round { diameter_mm } => [diameter_mm; 2],
                    Opening::Rectangle { width_mm, depth_mm } => [width_mm, depth_mm],
                };
                let mut sizes = vec![w, d, *overhang_mm, *thickness_mm, *flange_mm];
                sizes.extend(*knob_mm);
                (&[], sizes)
            }
            Self::Feet {
                plan,
                form,
                height_mm,
                inset_mm,
                lean_deg,
                flare_mm,
                turn_deg,
            } => {
                ensure(
                    (-MAX_LEAN_DEG..=MAX_LEAN_DEG).contains(lean_deg),
                    "굽과 다리의 기울기는 -60도에서 60도 사이여야 합니다",
                )?;
                ensure(
                    inset_mm.abs() <= MAX_DIMENSION_MM && turn_deg.abs() <= 360.0,
                    "굽과 다리의 자리가 올바르지 않습니다",
                )?;
                let (points, corner, mut sizes) = plan
                    .as_ref()
                    .map_or(Ok((&[][..], 0.0, Vec::new())), Plan::measures)?;
                ensure(
                    [corner, *flare_mm]
                        .iter()
                        .all(|r| (0.0..=MAX_DIMENSION_MM).contains(r)),
                    "둥글기는 0 이상이어야 합니다",
                )?;
                sizes.push(*height_mm);
                match *form {
                    FeetForm::Ring { width_mm, notches } => {
                        sizes.push(width_mm);
                        if let Some(n) = notches {
                            ensure(
                                (1..=MAX_FEET).contains(&n.count),
                                "따낼 자리는 1곳에서 24곳 사이여야 합니다",
                            )?;
                            sizes.extend([n.width_mm, n.height_mm]);
                        }
                    }
                    FeetForm::Legs {
                        count,
                        width_mm,
                        tip_mm,
                        thickness_mm,
                        ..
                    } => {
                        ensure(
                            (2..=MAX_FEET).contains(&count),
                            "다리는 2개에서 24개 사이여야 합니다",
                        )?;
                        sizes.extend([width_mm, tip_mm, thickness_mm]);
                    }
                }
                (points, sizes)
            }
            // 메시는 만들 때 검사를 마쳤다.
            Self::Sculpted { source, .. } => {
                ensure(
                    depth < MAX_NESTING,
                    "조각과 합치기를 너무 여러 번 겹쳤습니다",
                )?;
                return source.validate_nested(depth + 1);
            }
            Self::Boolean { parts, .. } => {
                ensure(
                    (2..=MAX_PARTS).contains(&parts.len()),
                    "파트는 2개 이상 50개 이하여야 합니다",
                )?;
                ensure(depth < MAX_NESTING, "합치기를 너무 여러 번 겹쳤습니다")?;
                for part in parts {
                    validate_name(&part.name)?;
                    part.transform.validate()?;
                    part.generator.validate_nested(depth + 1)?;
                }
                return Ok(());
            }
        };
        check_points(points)?;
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
    fn inverse_and_compose_match_applying_in_order() {
        let a = Transform {
            position: [10.0, -4.0, 3.0],
            rotation_quaternion: [0.5, 0.5, -0.5, 0.5],
        };
        let b = Transform {
            position: [1.0, 2.0, 30.0],
            rotation_quaternion: [0.0, 0.6, 0.0, 0.8],
        };
        let p = [7.0, -2.0, 5.0];
        let near = |x: [f64; 3], y: [f64; 3]| x.iter().zip(y).all(|(x, y)| (x - y).abs() < 1e-12);
        assert!(near(a.compose(&b).apply(p), a.apply(b.apply(p))));
        assert!(near(a.inverse().apply(a.apply(p)), p));
    }

    #[test]
    fn generator_uses_documented_json_shape() {
        let json = r#"{"type":"cylinder","diameterMm":80.0,"heightMm":90.0,"wallMm":4.0}"#;
        let generator: Generator = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&generator).unwrap(), json);
    }
}
