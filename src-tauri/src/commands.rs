use crate::transfer::encode_mesh;
use ceramic_geometry::cylinder;
use tauri::ipc::Response;

/// 원통 메시를 만들어 바이너리로 돌려준다. 형식은 `transfer::encode_mesh` 참고.
#[tauri::command(async)]
pub fn generate_cylinder(
    radius: f64,
    height: f64,
    radial_segments: u32,
    vertical_segments: u32,
) -> Result<Response, String> {
    let mesh =
        cylinder(radius, height, radial_segments, vertical_segments).map_err(|e| e.to_string())?;
    Ok(Response::new(encode_mesh(&mesh)))
}

#[cfg(feature = "ipc-bench")]
#[tauri::command]
pub fn finish_bench(app: tauri::AppHandle, report: String) {
    println!("{report}");
    app.exit(0);
}
