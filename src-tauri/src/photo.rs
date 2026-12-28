//! 사진에서 단면 만들기. 사진은 화면이 해독해 픽셀로 보내므로 파일에는 접근하지 않는다.

use crate::commands::{text, Result};
use crate::state::AppState;
use ceramic_application::{draft_from_photo, PhotoDraft, PhotoOptions};
use ceramic_domain::PhotoImage;
use ceramic_geometry::Photo;
use std::sync::Arc;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::State;

/// 가져오는 중인 사진.
#[derive(Default)]
pub struct Import {
    pixels: Option<Arc<Photo>>,
    /// 객체가 가리키기 전까지 사진이 사라지지 않게 붙잡아 둔다.
    #[expect(dead_code)]
    image: Option<PhotoImage>,
}

fn raw<'a>(request: &'a Request) -> Result<&'a [u8]> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes),
        InvokeBody::Json(_) => Err("사진을 읽지 못했습니다".into()),
    }
}

/// 리틀 엔디언 `[너비 u32][높이 u32][rgba...]`를 받아 둔다.
#[tauri::command(async)]
pub fn load_photo(state: State<AppState>, request: Request) -> Result<()> {
    let broken = || "사진을 읽지 못했습니다".to_string();
    let (width, rest) = raw(&request)?.split_first_chunk().ok_or_else(broken)?;
    let (height, rgba) = rest.split_first_chunk().ok_or_else(broken)?;
    let size = |bytes: &[u8; 4]| u32::from_le_bytes(*bytes) as usize;
    let photo = Photo::new(size(width), size(height), rgba.to_vec()).map_err(text)?;
    state.import().pixels = Some(Arc::new(photo));
    Ok(())
}

#[tauri::command(async)]
pub fn trace_photo(state: State<AppState>, options: PhotoOptions) -> Result<PhotoDraft> {
    let photo = state.import().pixels.clone();
    let photo = photo.ok_or("먼저 사진을 넣어 주세요")?;
    draft_from_photo(&photo, &options).map_err(text)
}

/// 단면 뒤에 깔 JPEG를 받아 두고 ID를 돌려준다. 픽셀은 더 쓰지 않으므로 버린다.
#[tauri::command(async)]
pub fn keep_photo(state: State<AppState>, request: Request) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let image = PhotoImage::new(id.clone(), raw(&request)?.to_vec()).map_err(text)?;
    *state.import() = Import {
        pixels: None,
        image: Some(image),
    };
    Ok(id)
}

#[tauri::command(async)]
pub fn photo_image(id: String) -> Result<Response> {
    let image = PhotoImage::find(&id).ok_or("사진을 찾을 수 없습니다")?;
    Ok(Response::new(image.jpeg().to_vec()))
}
