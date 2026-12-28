//! 브러시 획 처리. 화면은 커서의 광선만 보내고, 계산한 정점만 돌려받는다.

use crate::commands::{text, Applied, Result};
use crate::state::AppState;
use crate::transfer::encode_moved;
use ceramic_application::{sculptor, AppError};
use ceramic_domain::{Generator, SculptMesh};
use ceramic_geometry::{Brush, Ray, SculptTool, Sculptor};
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::State;

/// 조각 중인 객체. 획 사이에도 남겨 두어 다음 획을 바로 시작한다.
pub struct SculptSession {
    id: String,
    mesh: SculptMesh,
    sculptor: Sculptor,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolArg {
    Pinch,
    Push,
    Pull,
    Build,
    Paddle,
    Smooth,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrushArg {
    tool: ToolArg,
    radius_mm: f64,
    depth_mm: f64,
    min_wall_mm: f64,
    repeat: u32,
    invert: bool,
}

impl BrushArg {
    fn resolve(self) -> Result<Brush> {
        let valid = (0.5..=500.0).contains(&self.radius_mm)
            && (0.01..=50.0).contains(&self.depth_mm)
            && (0.0..=100.0).contains(&self.min_wall_mm)
            && (1..=36).contains(&self.repeat);
        if !valid {
            return Err("브러시 값이 올바르지 않습니다".into());
        }
        Ok(Brush {
            tool: match self.tool {
                ToolArg::Pinch => SculptTool::Pinch,
                ToolArg::Push => SculptTool::Push,
                ToolArg::Pull => SculptTool::Pull,
                ToolArg::Build => SculptTool::Build,
                ToolArg::Paddle => SculptTool::Paddle,
                ToolArg::Smooth => SculptTool::Smooth,
            },
            radius: self.radius_mm,
            depth: self.depth_mm,
            min_wall: self.min_wall_mm,
            repeat: self.repeat,
            invert: self.invert,
        })
    }
}

/// 객체 자신의 축 기준 광선.
#[derive(Clone, Copy, Deserialize)]
pub struct RayArg {
    origin: [f64; 3],
    direction: [f64; 3],
}

impl From<RayArg> for Ray {
    fn from(r: RayArg) -> Self {
        Self {
            origin: r.origin,
            direction: r.direction,
        }
    }
}

#[derive(Serialize)]
pub struct HitView {
    point: [f64; 3],
    normal: [f64; 3],
}

/// 문서의 현재 메시에 맞는 세션을 준비한 뒤 `work`를 실행한다.
fn with_session<T>(
    state: &AppState,
    id: &str,
    work: impl FnOnce(&mut SculptSession) -> T,
) -> Result<T> {
    let mesh = match &state.document().object(id).map_err(text)?.generator {
        Generator::Sculpted { mesh, .. } => mesh.clone(),
        _ => return Err("조각할 수 있는 객체가 아닙니다".into()),
    };
    let mut slot = state.sculpt();
    if !slot.as_ref().is_some_and(|s| s.id == id && s.mesh == mesh) {
        *slot = Some(SculptSession {
            id: id.into(),
            sculptor: sculptor(&mesh),
            mesh,
        });
    }
    Ok(work(slot.as_mut().expect("바로 위에서 채웠다")))
}

/// 커서가 가리키는 표면. 브러시 크기를 표시하는 데 쓴다.
#[tauri::command(async)]
pub fn sculpt_pick(state: State<AppState>, id: String, ray: RayArg) -> Result<Option<HitView>> {
    with_session(&state, &id, |session| {
        session.sculptor.pick(ray.into()).map(|hit| HitView {
            point: hit.point,
            normal: hit.normal,
        })
    })
}

/// 획을 시작하고 움직인 정점을 돌려준다. 표면에 닿지 않으면 빈 응답.
#[tauri::command(async)]
pub fn sculpt_begin(
    state: State<AppState>,
    id: String,
    brush: BrushArg,
    ray: RayArg,
) -> Result<Response> {
    let brush = brush.resolve()?;
    with_session(&state, &id, |session| {
        match session.sculptor.begin(brush, ray.into()) {
            Some(moved) => Response::new(encode_moved(session.sculptor.positions(), &moved)),
            None => Response::new(Vec::new()),
        }
    })
}

#[tauri::command(async)]
pub fn sculpt_extend(state: State<AppState>, rays: Vec<RayArg>) -> Response {
    let rays: Vec<Ray> = rays.into_iter().map(Ray::from).collect();
    let mut slot = state.sculpt();
    Response::new(slot.as_mut().map_or(Vec::new(), |session| {
        let moved = session.sculptor.extend(&rays);
        encode_moved(session.sculptor.positions(), &moved)
    }))
}

/// 획을 문서에 남긴다. 움직인 것이 없으면 `None`.
#[tauri::command(async)]
pub fn sculpt_end(state: State<AppState>, expected_revision: u64) -> Result<Option<Applied>> {
    // 세션을 쥔 채 문서를 잠그는 곳은 여기뿐이다. `with_session`은 문서를 놓은 뒤 세션을 잡는다.
    let mut slot = state.sculpt();
    let Some(mut session) = slot.take() else {
        return Err(text(AppError::RevisionConflict));
    };
    if let Some(positions) = session.sculptor.finish() {
        let mut document = state.document();
        // 거부되면 세션을 버린다. 다음 획은 문서에 남아 있는 메시에서 다시 시작한다.
        session.mesh = document
            .commit_stroke(expected_revision, &session.id, &session.mesh, &positions)
            .map_err(text)?;
        let applied = Applied {
            document: document.view(),
            created_id: None,
        };
        drop(document);
        *slot = Some(session);
        return Ok(Some(applied));
    }
    *slot = Some(session);
    Ok(None)
}
