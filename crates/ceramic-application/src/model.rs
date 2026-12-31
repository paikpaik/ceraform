use crate::feet::{feet_drop, feet_of, tipping, NOT_ATTACHED};
use crate::join::join_mesh;
use crate::lid::body;
use crate::sculpt::triangles;
use crate::surface::build_surface;
use crate::wheel::{section_of, thrown_of};
use crate::AppError;
use ceramic_domain::{
    BooleanOperation, Clay, Generator, HandleSection, Opening, Part, Plan, SceneObject,
};
use ceramic_geometry as geo;
use ceramic_geometry::{Outline, Piece, Probe, Seam, TriangleMesh};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub(crate) const RADIAL_SEGMENTS: u32 = 128;

/// 생성 파라미터로 완성 크기 메시를 만든다. 결과는 항상 닫힌 솔리드다.
pub fn build_mesh(generator: &Generator) -> Result<TriangleMesh, AppError> {
    generator.validate()?;
    if let Generator::Boolean {
        operation,
        trim_inside,
        parts,
    } = generator
    {
        return join_mesh(*operation, *trim_inside, parts);
    }
    if let Generator::Sculpted { mesh, .. } = generator {
        return Ok(triangles(mesh));
    }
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
        Generator::Tray { .. } => tray_of(generator).expect("판 기물이다").mesh(),
        Generator::Sweep { .. } => handle_of(generator)
            .expect("손잡이다")
            .and_then(|handle| handle.mesh()),
        Generator::Coil { .. } => coil_of(generator).expect("코일이다")?.mesh(RADIAL_SEGMENTS),
        Generator::Freeform { .. } => freeform_of(generator).expect("자유형이다")?.mesh(),
        &Generator::Bowl {
            diameter_mm,
            height_mm,
            foot_mm,
            wall_mm,
        } => geo::bowl(diameter_mm, height_mm, foot_mm, wall_mm)?.mesh(RADIAL_SEGMENTS),
        Generator::Wheel { .. } => section_of(generator)?.mesh(RADIAL_SEGMENTS),
        Generator::Spout {
            path,
            base_mm,
            tip_mm,
            wall_mm,
            ..
        } => Ok(geo::spout(path, *base_mm, *tip_mm, *wall_mm)?.mesh()),
        &Generator::Lid {
            opening,
            overhang_mm,
            thickness_mm,
            flange_mm,
            clearance_mm,
            knob_mm,
        } => geo::Lid {
            opening: match opening {
                Opening::Round { diameter_mm } => geo::Opening::Round(diameter_mm),
                Opening::Rectangle { width_mm, depth_mm } => {
                    geo::Opening::Rectangle(width_mm, depth_mm)
                }
            },
            overhang: overhang_mm,
            thickness: thickness_mm,
            flange: flange_mm,
            clearance: clearance_mm,
            knob: knob_mm,
        }
        .mesh(RADIAL_SEGMENTS),
        Generator::Feet { plan, .. } => {
            let plan = plan
                .as_ref()
                .ok_or_else(|| AppError::Invalid(NOT_ATTACHED.into()))?;
            feet_of(generator)
                .expect("굽이다")
                .mesh(&plan_of(plan), None)
        }
        Generator::Boolean { .. } | Generator::Sculpted { .. } => {
            unreachable!("위에서 처리했다")
        }
    }?;
    mesh.validate().map_err(|defect| {
        AppError::Invalid(format!("닫힌 형상을 만들 수 없습니다 ({defect:?})"))
    })?;
    Ok(mesh)
}

/// 손잡이면 계산에 쓰는 값으로 옮긴다.
pub(crate) fn handle_of(generator: &Generator) -> Option<Result<geo::Handle, geo::GeometryError>> {
    let Generator::Sweep {
        path,
        width_mm,
        thickness_mm,
        end,
        section,
        flare_mm,
    } = generator
    else {
        return None;
    };
    let start = [*width_mm, *thickness_mm];
    Some(geo::handle(&geo::HandleSpec {
        control: path,
        section: match section {
            HandleSection::Oval => geo::Section::Oval,
            HandleSection::Strap => geo::Section::Strap,
            HandleSection::Groove => geo::Section::Groove,
            HandleSection::Half => geo::Section::Half,
        },
        ends: [start, end.map_or(start, |e| [e.width_mm, e.thickness_mm])],
        flare: *flare_mm,
    }))
}

/// 코일 기물이면 쌓은 모양을 만든다.
pub(crate) fn coil_of(
    generator: &Generator,
) -> Option<Result<geo::CoilVessel, geo::GeometryError>> {
    let Generator::Coil {
        plan,
        path,
        coil_mm,
        tip_mm,
        rows,
        base_mm,
        smoothed,
    } = generator
    else {
        return None;
    };
    let rows: Vec<_> = rows
        .iter()
        .map(|r| (r.row as usize - 1, r.coil_mm))
        .collect();
    Some(geo::coil_vessel(&geo::CoilSpec {
        plan: plan.as_ref().map(plan_of).as_ref(),
        path,
        coil: *coil_mm,
        tip: *tip_mm,
        rows: &rows,
        base: *base_mm,
        smoothed: geo::Smoothed {
            outside: smoothed.outside(),
            inside: smoothed.inside(),
        },
    }))
}

/// 자유형 기물이면 점을 지나는 모양을 만든다.
pub(crate) fn freeform_of(
    generator: &Generator,
) -> Option<Result<geo::Freeform, geo::GeometryError>> {
    let Generator::Freeform {
        rings,
        wall_mm,
        rim_mm,
        floor_mm,
        corner_mm,
        edges,
    } = generator
    else {
        return None;
    };
    let edges: Vec<_> = edges
        .iter()
        .map(|e| geo::Edge {
            ring: e.ring,
            point: e.point,
            level: e.level,
            upright: e.upright,
        })
        .collect();
    Some(geo::freeform(&geo::FreeformSpec {
        rings,
        wall: *wall_mm,
        rim: rim_mm.unwrap_or(*wall_mm),
        floor: *floor_mm,
        corner: *corner_mm,
        edges: &edges,
    }))
}

/// 옆에서 본 코일 한 줄. 완성 크기이고 중심은 벽 중심선과 같은 좌표다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoilRowView {
    pub center: [f64; 2],
    pub diameter_mm: f64,
}

pub fn coil_view(generator: &Generator) -> Result<Vec<CoilRowView>, AppError> {
    generator.validate()?;
    let vessel = coil_of(generator)
        .ok_or_else(|| AppError::Invalid("코일 기물이 아닌 객체입니다".into()))??;
    Ok(vessel
        .rows
        .iter()
        .map(|row| CoilRowView {
            center: row.center,
            diameter_mm: row.diameter,
        })
        .collect())
}

pub(crate) fn plan_of(plan: &Plan) -> geo::Plan {
    match *plan {
        Plan::Polygon {
            sides,
            diameter_mm,
            corner_mm,
        } => geo::Plan::Polygon {
            sides,
            diameter: diameter_mm,
            corner: corner_mm,
        },
        Plan::Rectangle {
            width_mm,
            depth_mm,
            corner_mm,
        } => geo::Plan::Rectangle {
            width: width_mm,
            depth: depth_mm,
            corner: corner_mm,
        },
        Plan::Ellipse { width_mm, depth_mm } => geo::Plan::Ellipse {
            width: width_mm,
            depth: depth_mm,
        },
        Plan::Drawn {
            ref outline,
            corner_mm,
        } => geo::Plan::Drawn {
            outline: outline.clone(),
            corner: corner_mm,
        },
    }
}

/// 판 기물이면 계산에 쓰는 값으로 옮긴다.
pub(crate) fn tray_of(generator: &Generator) -> Option<geo::Tray> {
    let Generator::Tray {
        plan,
        height_mm,
        lean_deg,
        wall_mm,
        floor_mm,
        lip_mm,
        fillet_mm,
        edge_mm,
        dividers,
    } = generator
    else {
        return None;
    };
    Some(geo::Tray {
        plan: plan_of(plan),
        height: *height_mm,
        lean_deg: *lean_deg,
        wall: *wall_mm,
        floor: *floor_mm,
        lip: *lip_mm,
        fillet: *fillet_mm,
        edge: *edge_mm,
        dividers: dividers.as_ref().map(|d| geo::Dividers {
            height: d.height_mm,
            thickness: d.thickness_mm,
            corner: d.corner_mm,
            cuts: d
                .cuts
                .iter()
                .map(|c| geo::Cut {
                    cell: c.cell,
                    angle_deg: c.angle_deg,
                    at: c.at_mm,
                })
                .collect(),
        }),
    })
}

/// 위에서 본 판 기물. 좌표는 `[x, z]`이고 완성 크기다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayView {
    pub rim: Vec<[f64; 2]>,
    /// 칸막이가 없으면 비어 있다.
    pub cells: Vec<TrayCell>,
    /// 칸막이마다 가운데 선의 두 끝
    pub cuts: Vec<[[f64; 2]; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayCell {
    pub outline: Vec<[f64; 2]>,
    /// 칸막이 높이까지 담기는 양
    pub capacity_ml: f64,
}

pub fn tray_view(generator: &Generator) -> Result<TrayView, AppError> {
    generator.validate()?;
    let tray =
        tray_of(generator).ok_or_else(|| AppError::Invalid("판 기물이 아닌 객체입니다".into()))?;
    let view = tray.plan_view()?;
    Ok(TrayView {
        rim: view.rim,
        cells: view
            .cells
            .into_iter()
            .map(|cell| TrayCell {
                outline: cell.outline,
                capacity_ml: cell.volume / 1000.0,
            })
            .collect(),
        cuts: view.cuts,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    /// 소성 후 완성 크기.
    Finished,
    /// 수축을 보정한 성형 크기.
    Forming,
}

impl Basis {
    pub(crate) fn scale(self, clay: &Clay) -> f64 {
        match self {
            Self::Finished => 1.0,
            Self::Forming => clay.forming_scale(),
        }
    }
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
    /// 준비할 젖은 점토. 코일은 눌리기 전, 물레는 굽을 깎기 전의 부피로 계산한다.
    pub clay_volume_cm3: f64,
    pub clay_mass_g: f64,
    /// 가득 채웠을 때의 완성 용량. 담을 수 없는 형상이면 `None`.
    pub capacity_ml: Option<f64>,
    /// 입구보다 낮은 곳에서 물이 넘치면 바닥에서 잰 그 높이. 물대 끝이 낮거나 벽에 구멍이 있는 경우다.
    pub spills_at_mm: Option<f64>,
    pub coils: Option<CoilPlan>,
    /// 사방이 막힌 빈 공간의 수. 공기구멍이 없으면 소성할 때 터질 수 있다.
    pub trapped_voids: usize,
    /// 굽이나 다리로 섰을 때 이만큼 기울면 넘어진다. 붙인 굽과 다리가 없으면 `None`.
    pub tips_at_deg: Option<f64>,
}

/// 성형할 때 준비할 코일. 치수는 모두 성형 크기(mm)다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoilPlan {
    /// 아래에서부터 한 줄씩의 굵기와 필요한 길이.
    pub diameters_mm: Vec<f64>,
    pub lengths_mm: Vec<f64>,
}

pub(crate) fn size_of(mesh: &TriangleMesh, scale: f64) -> Size {
    let (lo, hi) = mesh.bounds().expect("검증된 메시는 비어 있지 않다");
    Size {
        width: (hi[0] - lo[0]) * scale,
        height: (hi[1] - lo[1]) * scale,
        depth: (hi[2] - lo[2]) * scale,
    }
}

pub fn inspect(generator: &Generator, clay: &Clay) -> Result<Inspection, AppError> {
    let mesh = build_mesh(generator)?;
    let (lo, hi) = mesh.bounds().expect("검증된 메시는 비어 있지 않다");
    let k = clay.forming_scale();
    let finished_volume_cm3 = mesh.volume() / 1000.0;
    let forming_volume_cm3 = finished_volume_cm3 * k.powi(3);
    let trapped_voids = mesh.shell_volumes().iter().filter(|&&v| v < 0.0).count();
    // 합친 형상의 코일은 바탕이 되는 첫 파트를 보고 안내한다.
    let vessel = coil_of(foundation(generator)).transpose()?;
    let (capacity_mm3, spill) = if trapped_voids == 0 {
        capacity(generator, &mesh)?
    } else {
        (None, None)
    };
    let spills_at_mm = match spill {
        Some(level) => {
            let (body, _) = body(generator);
            let pot = build_mesh(body)?;
            // 자유형의 입구는 일부러 높낮이를 준 것이므로 몸통만 있을 때 넘치는 높이에 견준다.
            let brim = if matches!(foundation(body), Generator::Freeform { .. }) {
                geo::water(&pot).level
            } else {
                Probe::new(&pot)
                    .mouth(1.0, false)
                    .map_or(hi[1], |mouth| mouth.top)
            };
            // 손으로 빚은 입구의 자잘한 높낮이는 알리지 않는다.
            const UNEVEN_MM: f64 = 3.0;
            (level < brim - UNEVEN_MM).then_some(level - lo[1])
        }
        None => None,
    };
    let clay_volume_cm3 = clay_volume(generator, &mesh)? / 1000.0 * k.powi(3);
    Ok(Inspection {
        finished: size_of(&mesh, 1.0),
        forming: size_of(&mesh, k),
        finished_volume_cm3,
        forming_volume_cm3,
        clay_volume_cm3,
        clay_mass_g: clay_volume_cm3 * clay.density_g_per_cm3,
        capacity_ml: capacity_mm3.map(|v| v / 1000.0),
        spills_at_mm,
        coils: vessel.map(|v| CoilPlan {
            diameters_mm: v.rows.iter().map(|r| r.diameter * k).collect(),
            lengths_mm: v.rows.iter().map(|r| r.length * k).collect(),
        }),
        trapped_voids,
        tips_at_deg: (feet_drop(generator) > 0.0).then(|| tipping(&mesh)),
    })
}

/// 합치거나 조각한 형상이면 바탕이 되는 처음 형상을 끝까지 따라간다.
pub(crate) fn foundation(generator: &Generator) -> &Generator {
    match generator {
        Generator::Boolean { parts, .. } => foundation(&parts[0].generator),
        Generator::Sculpted { source, .. } => foundation(source),
        other => other,
    }
}

/// 가득 채웠을 때의 안쪽 부피(mm³)와, 실제 모양에서 쟀으면 넘치는 높이. `mesh`는 `generator`로 만든 형상이다.
///
/// 물을 담는 공간이 온전하다고 말할 수 없으면 `None`.
fn capacity(
    generator: &Generator,
    mesh: &TriangleMesh,
) -> Result<(Option<f64>, Option<f64>), AppError> {
    let volume = match *generator {
        Generator::Bowl {
            diameter_mm,
            height_mm,
            foot_mm,
            wall_mm,
        } => {
            let bowl = geo::bowl(diameter_mm, height_mm, foot_mm, wall_mm)?;
            Some(bowl.cavity(RADIAL_SEGMENTS)?.volume())
        }
        Generator::Wheel { .. } => {
            let space = section_of(generator)?.cavity(RADIAL_SEGMENTS)?;
            Some(space.volume())
        }
        Generator::Coil { .. } => Some(coil_of(generator).expect("코일이다")?.capacity()?),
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
        Generator::Tray { .. } => Some(tray_of(generator).expect("판 기물이다").capacity()?),
        // 입구의 높낮이가 다르므로 가장 낮은 곳까지 담긴다.
        Generator::Freeform { .. } => Some(geo::water(mesh).volume),
        // 합치거나 깎거나 조각하면 입구와 안쪽이 달라질 수 있어 실제 모양에서 잰다.
        Generator::Boolean { .. } | Generator::Sculpted { .. } => {
            // 표면의 얕은 자국에 고이는 물은 용량으로 보지 않는다.
            const PUDDLE_MM3: f64 = 1000.0;
            let water = geo::water(mesh);
            let holds = water.volume >= PUDDLE_MM3;
            return Ok(if holds {
                (Some(water.volume), Some(water.level))
            } else {
                (None, None)
            });
        }
        _ => None,
    };
    Ok((volume, None))
}

/// 준비할 점토의 완성 기준 부피(mm³). `mesh`는 `generator`로 만든 형상이다.
fn clay_volume(generator: &Generator, mesh: &TriangleMesh) -> Result<f64, AppError> {
    Ok(match generator {
        Generator::Coil { .. } => coil_of(generator).expect("코일이다")?.raw_clay_volume()?,
        // 굽은 깎아서 만들므로 깎기 전의 양이 필요하다.
        Generator::Wheel { .. } => thrown_of(generator)?.mesh(RADIAL_SEGMENTS)?.volume(),
        Generator::Boolean {
            operation, parts, ..
        } => {
            let mut clay = Vec::with_capacity(parts.len());
            // 굽과 다리는 붙은 모양 그대로 든다.
            let shaped = |p: &&Part| !matches!(p.generator, Generator::Feet { .. });
            for part in parts.iter().filter(shaped) {
                let mesh = build_mesh(&part.generator)?;
                clay.push((clay_volume(&part.generator, &mesh)?, mesh.volume()));
            }
            match operation {
                // 코일처럼 완성 형상보다 많이 드는 만큼을 더한다.
                BooleanOperation::Union => {
                    mesh.volume() + clay.iter().map(|(raw, solid)| raw - solid).sum::<f64>()
                }
                // 깎아 내기 전의 덩어리가 필요하다.
                BooleanOperation::Difference => clay[0].0,
            }
        }
        // 손으로 붙이거나 깎아 달라진 만큼을 처음 필요한 양에 더한다.
        Generator::Sculpted { source, .. } => {
            let before = build_mesh(source)?;
            clay_volume(source, &before)? + mesh.volume() - before.volume()
        }
        _ => mesh.volume(),
    })
}

/// 재단 조각의 세로 이음매.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SeamChoice {
    Butt,
    Miter,
    /// 폭은 재단하는 판에서 그대로 재는 값이라 수축 보정을 하지 않는다.
    Overlap {
        width_mm: f64,
    },
}

const MAX_OVERLAP_MM: f64 = 100.0;

impl SeamChoice {
    /// `around`는 원통 벽의 둘레(mm).
    fn for_cylinder(self, around: f64) -> Result<Seam, AppError> {
        match self {
            Self::Butt => Ok(Seam::Butt),
            Self::Miter => Ok(Seam::Miter),
            Self::Overlap { width_mm }
                if width_mm > 0.0 && width_mm <= MAX_OVERLAP_MM && width_mm < around =>
            {
                Ok(Seam::Overlap(width_mm))
            }
            Self::Overlap { .. } => Err(AppError::Invalid(format!(
                "겹침 폭은 0보다 크고 {MAX_OVERLAP_MM}mm 이하이며 벽 둘레보다 짧아야 합니다"
            ))),
        }
    }

    /// 상자 모서리는 겹칠 수 없어 겹침을 맞댐으로 다룬다.
    fn for_box(self) -> Seam {
        match self {
            Self::Miter => Seam::Miter,
            Self::Butt | Self::Overlap { .. } => Seam::Butt,
        }
    }
}

/// 판으로 만드는 형상을 재단할 조각으로 나눈다. 펼칠 수 없으면 이유를 돌려준다.
pub fn unfold(
    generator: &Generator,
    basis: Basis,
    clay: &Clay,
    seam: SeamChoice,
) -> Result<Vec<Piece>, AppError> {
    build_mesh(generator)?;
    let k = basis.scale(clay);
    match *generator {
        Generator::Extrusion {
            ref outline,
            thickness_mm,
        } => Ok(vec![Piece::new(
            "판",
            1,
            Outline::Polygon(outline.iter().map(|p| p.map(|v| v * k)).collect()),
            thickness_mm * k,
        )]),
        Generator::Box {
            width_mm,
            depth_mm,
            height_mm,
            wall_mm: Some(wall),
        } => Ok(geo::unfold_open_box(
            width_mm * k,
            depth_mm * k,
            height_mm * k,
            wall * k,
            seam.for_box(),
        )),
        Generator::Cylinder {
            diameter_mm,
            height_mm,
            wall_mm: Some(wall),
        } => Ok(geo::unfold_cup(
            diameter_mm * k,
            height_mm * k,
            wall * k,
            seam.for_cylinder(std::f64::consts::PI * (diameter_mm - wall) * k)?,
        )),
        Generator::Tray { .. } => {
            let tray = tray_of(generator).expect("판 기물이다").scaled(k);
            // 겹침은 가장 짧은 둘레보다 훨씬 짧아야 하므로 바닥 둘레에 견준다.
            let base = tray.unfold(Seam::Butt)?;
            let [w, d] = base[0].outline.bounds().1;
            Ok(tray.unfold(seam.for_cylinder(2.0 * w.min(d))?)?)
        }
        Generator::Feet { ref plan, .. } => {
            let plan = plan_of(plan.as_ref().expect("위에서 만들어 보았다"));
            let feet = feet_of(generator).expect("굽이다").scaled(k);
            // 겹침은 굽 둘레보다 훨씬 짧아야 하므로 바깥 폭에 견준다.
            let (lo, hi) = feet
                .mesh(&plan.scaled(k), None)?
                .bounds()
                .expect("비어 있지 않다");
            let narrow = (hi[0] - lo[0]).min(hi[2] - lo[2]);
            Ok(feet.unfold(&plan.scaled(k), seam.for_cylinder(2.0 * narrow)?)?)
        }
        Generator::Box { .. } | Generator::Cylinder { .. } => Err(AppError::Invalid(
            "속이 찬 형상은 판으로 재단하지 않습니다. 속 비우기를 켜 주세요".into(),
        )),
        Generator::Lid { .. } => Err(AppError::Invalid(
            "뚜껑은 재단 템플릿을 만들지 않습니다. 치수를 보고 판과 턱을 잘라 주세요".into(),
        )),
        Generator::Sweep { .. }
        | Generator::Coil { .. }
        | Generator::Freeform { .. }
        | Generator::Bowl { .. }
        | Generator::Wheel { .. }
        | Generator::Spout { .. } => Err(AppError::Invalid(
            "휘어진 형상은 평면으로 정확히 펼칠 수 없습니다".into(),
        )),
        Generator::Boolean { .. } => Err(AppError::Invalid(
            "합친 형상은 분리한 뒤 파트별로 재단해 주세요".into(),
        )),
        Generator::Sculpted { .. } => Err(AppError::Invalid(
            "조각한 형상은 평면으로 정확히 펼칠 수 없습니다".into(),
        )),
    }
}

/// 배치와 치수 기준을 적용한 출력용 메시.
///
/// 3D 프린터 프로그램의 관례에 맞춰 Z축이 위를 향하도록 바꾼다. 파트끼리의 상대 위치는 유지된다.
pub fn export_mesh(
    object: &SceneObject,
    basis: Basis,
    clay: &Clay,
) -> Result<TriangleMesh, AppError> {
    let mut mesh = build_surface(&object.generator, &object.textures, object.touch.as_ref())?;
    let scale = basis.scale(clay);
    for p in &mut mesh.positions {
        let [x, y, z] = object.transform.apply(*p).map(|v| v * scale);
        *p = [x, -z, y];
    }
    mesh.validate()
        .map_err(|defect| AppError::Invalid(format!("출력 검증에 실패했습니다 ({defect:?})")))?;
    Ok(mesh)
}
