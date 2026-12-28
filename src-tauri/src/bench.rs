use crate::transfer::encode_mesh;
use tauri::ipc::Response;

#[tauri::command(async)]
pub fn generate_cylinder(
    radius: f64,
    height: f64,
    radial_segments: u32,
    vertical_segments: u32,
) -> Result<Response, String> {
    ceramic_geometry::cylinder(radius, height, radial_segments, vertical_segments)
        .map(|mesh| Response::new(encode_mesh(&mesh)))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn finish_bench(app: tauri::AppHandle, report: String) {
    println!("{report}");
    app.exit(0);
}
