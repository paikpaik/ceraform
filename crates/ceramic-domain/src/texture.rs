//! 표면에 찍거나 긋거나 눌러 남기는 문양. 형상은 기물에서 그때그때 만든다.

use crate::{ensure, Invalid};
use serde::{Deserialize, Serialize};

pub const MAX_TEXTURES: usize = 4;
/// 도장 그림 한 변의 칸 수
pub const STAMP_PIXELS: usize = 96;
const MAX_STAMPS: u32 = 1500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Texture {
    pub pattern: Pattern,
    pub depth_mm: f64,
    pub side: TextureSide,
    pub lay: TextureLay,
    /// 두를 때 아래에서 띄우는 거리. 안쪽은 바닥 가운데에서 잰다.
    pub low_mm: f64,
    /// 두를 때는 입구, 덮을 때는 가장자리에서 띄우는 거리
    pub high_mm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextureSide {
    Outside,
    Inside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextureLay {
    /// 옆면을 따라 두른다.
    Around,
    /// 위에서 덮는다.
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Pattern {
    Stamp {
        motif: Motif,
        size_mm: f64,
        columns: u32,
        rows: u32,
        /// 한 줄 걸러 반 칸씩 엇갈린다.
        stagger: bool,
        turn_deg: f64,
        /// 누르는 대신 돋운다.
        raised: bool,
    },
    Comb {
        /// 0이면 가로로 두르고 90이면 세로로 긋는다.
        angle_deg: f64,
        spacing_mm: f64,
        /// 물결의 높낮이. 0이면 곧다.
        wave_mm: f64,
        wavelength_mm: f64,
        /// 손으로 그은 듯한 흔들림. 0에서 1.
        loose: f64,
    },
    Cloth {
        angle_deg: f64,
        /// 실 사이의 간격
        spacing_mm: f64,
        loose: f64,
    },
    /// 손끝으로 눌러 나간 자국
    Fingers {
        size_mm: f64,
        /// 자리, 크기, 세기가 고르지 않은 정도. 0에서 1.
        loose: f64,
        seed: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Motif {
    Dot,
    Ring,
    Square,
    Flower,
    Leaf,
    /// 직접 고른 그림. 칸마다 눌리는 정도를 두 자리 16진수로, 윗줄 왼쪽부터 이어 쓴다.
    Image {
        pixels: String,
    },
}

impl Motif {
    /// 그림의 칸마다 눌리는 정도. 그림이 아니면 `None`.
    pub fn pressure(&self) -> Option<Vec<u8>> {
        let Self::Image { pixels } = self else {
            return None;
        };
        let digit = |b: u8| (b as char).to_digit(16).unwrap_or(0) as u8;
        Some(
            pixels
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[high, low]| digit(high) * 16 + digit(low))
                .collect(),
        )
    }
}

impl Texture {
    pub fn validate(&self) -> Result<(), Invalid> {
        ensure(
            (0.1..=10.0).contains(&self.depth_mm),
            "문양 깊이는 0.1mm 이상 10mm 이하여야 합니다",
        )?;
        ensure(
            [self.low_mm, self.high_mm]
                .iter()
                .all(|v| (0.0..=1000.0).contains(v)),
            "문양을 띄우는 거리는 0mm 이상 1,000mm 이하여야 합니다",
        )?;
        let angle = |v: f64| {
            ensure(
                (-180.0..=180.0).contains(&v),
                "문양 각도는 -180°에서 180° 사이여야 합니다",
            )
        };
        let spacing = |v: f64| {
            ensure(
                (1.0..=100.0).contains(&v),
                "문양 간격은 1mm 이상 100mm 이하여야 합니다",
            )
        };
        let loose = |v: f64| ensure((0.0..=1.0).contains(&v), "흔들림은 0에서 1 사이여야 합니다");
        match &self.pattern {
            Pattern::Stamp {
                motif,
                size_mm,
                columns,
                rows,
                turn_deg,
                ..
            } => {
                ensure(
                    (2.0..=300.0).contains(size_mm),
                    "도장 크기는 2mm 이상 300mm 이하여야 합니다",
                )?;
                ensure(
                    *columns >= 1 && *rows >= 1 && columns.saturating_mul(*rows) <= MAX_STAMPS,
                    "도장은 모두 1,500번까지 찍을 수 있습니다",
                )?;
                angle(*turn_deg)?;
                match motif {
                    Motif::Image { pixels } => ensure(
                        pixels.len() == 2 * STAMP_PIXELS * STAMP_PIXELS
                            && pixels.bytes().all(|b| b.is_ascii_hexdigit()),
                        "도장 그림을 읽을 수 없습니다",
                    ),
                    _ => Ok(()),
                }
            }
            Pattern::Comb {
                angle_deg,
                spacing_mm,
                wave_mm,
                wavelength_mm,
                loose: l,
            } => {
                angle(*angle_deg)?;
                spacing(*spacing_mm)?;
                ensure(
                    (0.0..=100.0).contains(wave_mm) && (5.0..=1000.0).contains(wavelength_mm),
                    "물결 높낮이는 100mm 이하, 길이는 5mm 이상 1,000mm 이하여야 합니다",
                )?;
                loose(*l)
            }
            Pattern::Cloth {
                angle_deg,
                spacing_mm,
                loose: l,
            } => {
                angle(*angle_deg)?;
                spacing(*spacing_mm)?;
                loose(*l)
            }
            Pattern::Fingers {
                size_mm, loose: l, ..
            } => {
                ensure(
                    (4.0..=60.0).contains(size_mm),
                    "손끝 크기는 4mm 이상 60mm 이하여야 합니다",
                )?;
                loose(*l)
            }
        }
    }
}

pub(crate) fn validate_textures(textures: &[Texture]) -> Result<(), Invalid> {
    ensure(
        textures.len() <= MAX_TEXTURES,
        "문양은 4가지까지 겹칠 수 있습니다",
    )?;
    textures.iter().try_for_each(Texture::validate)
}
