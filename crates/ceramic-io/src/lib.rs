//! 프로젝트, 점토 프리셋, STL 파일 입출력.

mod meshes;
mod template;
mod worksheet;

pub use template::{piece_drawings, save_drawings_pdf, save_drawings_svg, Paper, TemplateInfo};
pub use worksheet::{save_worksheet, worksheet_pages, Sheet, SECTION_ROOM};

use base64::{engine::general_purpose::STANDARD, Engine};
use ceramic_domain::{PhotoImage, Project, SCHEMA_VERSION};
use ceramic_geometry::TriangleMesh;
use meshes::StoredMesh;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const PROJECT_EXTENSION: &str = "ceramic";
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug)]
pub enum IoError {
    File(io::Error),
    TooLarge,
    Format(serde_json::Error),
    /// 이 앱보다 새로운 버전에서 저장한 파일.
    NewerVersion(u32),
    /// 파일에 담긴 조각 메시를 읽을 수 없음.
    BrokenMesh,
    /// 파일에 담긴 사진을 읽을 수 없음.
    BrokenPhoto,
    /// 재단 템플릿을 그리지 못한 이유.
    Template(String),
}

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File(e) => write!(f, "파일을 처리하지 못했습니다: {e}"),
            Self::TooLarge => f.write_str("파일이 너무 큽니다 (최대 256MB)"),
            Self::Format(e) => write!(f, "파일 형식이 올바르지 않습니다: {e}"),
            Self::NewerVersion(v) => {
                write!(f, "더 새로운 버전의 앱에서 저장한 파일입니다 (형식 {v})")
            }
            Self::BrokenMesh => f.write_str("파일에 담긴 조각 메시가 손상되었습니다"),
            Self::BrokenPhoto => f.write_str("파일에 담긴 사진이 손상되었습니다"),
            Self::Template(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for IoError {}

impl From<io::Error> for IoError {
    fn from(e: io::Error) -> Self {
        Self::File(e)
    }
}

impl From<serde_json::Error> for IoError {
    fn from(e: serde_json::Error) -> Self {
        Self::Format(e)
    }
}

fn read_limited(path: &Path) -> Result<Vec<u8>, IoError> {
    if fs::metadata(path)?.len() > MAX_FILE_BYTES {
        return Err(IoError::TooLarge);
    }
    Ok(fs::read(path)?)
}

/// 임시 파일에 다 쓴 뒤 교체해, 도중에 실패해도 기존 파일이 남게 한다.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), IoError> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "파일 이름이 없습니다"))?;
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp = path.with_file_name(temp_name);
    let result = File::create(&temp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    Ok(result?)
}

pub fn save_project(path: &Path, project: &Project) -> Result<(), IoError> {
    write_atomic(path, &encode_project(project, None)?)
}

/// 자동 저장한 프로젝트. 프로젝트 파일에 원본의 위치를 더한 것이라 그대로 열 수도 있다.
pub fn save_recovery(
    path: &Path,
    project: &Project,
    original: Option<&Path>,
) -> Result<(), IoError> {
    write_atomic(path, &encode_project(project, original)?)
}

/// 자동 저장한 프로젝트와 원본의 위치.
pub fn load_recovery(path: &Path) -> Result<(Project, Option<PathBuf>), IoError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Origin {
        recovered_from: Option<PathBuf>,
    }
    let project = load_project(path)?;
    let origin: Origin = serde_json::from_slice(&read_limited(path)?)?;
    Ok((project, origin.recovered_from))
}

fn encode_project(project: &Project, original: Option<&Path>) -> Result<Vec<u8>, IoError> {
    #[derive(Serialize)]
    struct File<'a> {
        #[serde(flatten)]
        project: &'a Project,
        #[serde(rename = "recoveredFrom", skip_serializing_if = "Option::is_none")]
        original: Option<&'a Path>,
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        meshes: BTreeMap<&'a str, StoredMesh>,
        /// base64로 적은 JPEG
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        photos: BTreeMap<&'a str, String>,
    }
    let meshes = project
        .objects
        .iter()
        .flat_map(|object| object.generator.sculpts())
        .map(|mesh| (mesh.id(), StoredMesh::from(mesh)))
        .collect();
    let photos = project
        .objects
        .iter()
        .flat_map(|object| object.generator.photos())
        .map(|image| (image.id(), STANDARD.encode(image.jpeg())))
        .collect();
    let mut bytes = serde_json::to_vec_pretty(&File {
        project,
        original,
        meshes,
        photos,
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// 형식과 버전만 확인한다. 내용 검증은 `Document::open`이 맡는다.
pub fn load_project(path: &Path) -> Result<Project, IoError> {
    parse_project(&read_limited(path)?)
}

/// 프로젝트 파일의 내용을 읽는다.
pub fn parse_project(bytes: &[u8]) -> Result<Project, IoError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Header {
        schema_version: u32,
        #[serde(default)]
        meshes: BTreeMap<String, StoredMesh>,
        #[serde(default)]
        photos: BTreeMap<String, String>,
    }
    let header: Header = serde_json::from_slice(bytes)?;
    if header.schema_version > SCHEMA_VERSION {
        return Err(IoError::NewerVersion(header.schema_version));
    }
    // 객체는 메시와 사진을 ID로 가리키므로, 객체를 읽는 동안 먼저 살아 있어야 한다.
    let _meshes = header
        .meshes
        .into_iter()
        .map(|(id, mesh)| mesh.restore(id))
        .collect::<Result<Vec<_>, _>>()?;
    let _photos = header
        .photos
        .into_iter()
        .map(|(id, text)| {
            let jpeg = STANDARD.decode(text).map_err(|_| IoError::BrokenPhoto)?;
            PhotoImage::new(id, jpeg).map_err(|_| IoError::BrokenPhoto)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::from_slice(bytes)?)
}

/// 점토나 유약 프리셋, 설정처럼 앱이 쓰는 작은 파일.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T, IoError> {
    Ok(serde_json::from_slice(&read_limited(path)?)?)
}

/// 저장된 것이 없으면 빈 목록.
pub fn load_presets<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, IoError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    load_json(path)
}

pub fn save_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), IoError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

pub fn save_picture(path: &Path, png: &[u8]) -> Result<(), IoError> {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(IoError::BrokenPhoto);
    }
    write_atomic(path, png)
}

/// 바이너리 STL. STL에는 단위가 없으므로 `note`를 헤더에 남긴다.
pub fn save_stl(path: &Path, mesh: &TriangleMesh, note: &str) -> Result<(), IoError> {
    write_atomic(path, &encode_stl(mesh, note))
}

/// OBJ. `mesh`는 STL과 같은 Z축이 위인 메시이고, 파일에는 OBJ의 관례대로 Y축을 위로 적는다.
pub fn save_obj(path: &Path, mesh: &TriangleMesh, name: &str, note: &str) -> Result<(), IoError> {
    write_atomic(path, encode_obj(mesh, name, note).as_bytes())
}

fn encode_obj(mesh: &TriangleMesh, name: &str, note: &str) -> String {
    use std::fmt::Write;
    // 줄이 바뀌면 다른 명령으로 읽힌다.
    let name = name.replace(char::is_control, " ");
    let mut out = format!("# Ceraform OBJ {note}\no {name}\n");
    for [x, y, z] in &mesh.positions {
        let _ = writeln!(out, "v {x:.5} {z:.5} {:.5}", -y);
    }
    for t in &mesh.indices {
        let [a, b, c] = t.map(|i| i + 1);
        let _ = writeln!(out, "f {a} {b} {c}");
    }
    out
}

fn encode_stl(mesh: &TriangleMesh, note: &str) -> Vec<u8> {
    let mut header = [b' '; 80];
    // "solid"로 시작하면 텍스트 STL로 오인하는 프로그램이 있다.
    let text = format!("Ceraform STL {note}");
    for (slot, byte) in header.iter_mut().zip(text.bytes()) {
        *slot = byte;
    }
    let mut out = Vec::with_capacity(84 + 50 * mesh.indices.len());
    out.extend(header);
    out.extend((mesh.indices.len() as u32).to_le_bytes());
    for t in &mesh.indices {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let u = [0, 1, 2].map(|i| b[i] - a[i]);
        let v = [0, 1, 2].map(|i| c[i] - a[i]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
        for value in n.map(|x| x / length).iter().chain(&a).chain(&b).chain(&c) {
            out.extend((*value as f32).to_le_bytes());
        }
        out.extend([0, 0]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramic_domain::Clay;

    #[test]
    fn failed_write_keeps_existing_file_and_leaves_no_temp() {
        let dir = tempfile::tempdir().unwrap();
        // 대상이 비어 있지 않은 폴더면 교체 단계에서 실패한다.
        let target = dir.path().join("a.ceramic");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep"), "x").unwrap();
        assert!(write_atomic(&target, b"new").is_err());
        assert_eq!(fs::read(target.join("keep")).unwrap(), b"x");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn reports_newer_and_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.ceramic");
        fs::write(&path, r#"{"schemaVersion": 99, "future": true}"#).unwrap();
        assert!(matches!(
            load_project(&path),
            Err(IoError::NewerVersion(99))
        ));
        fs::write(&path, "{").unwrap();
        assert!(matches!(load_project(&path), Err(IoError::Format(_))));
    }

    #[test]
    fn clay_presets_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/clays.json");
        assert!(load_presets::<Clay>(&path).unwrap().is_empty());
        save_json(&path, &[Clay::example()]).unwrap();
        assert_eq!(load_presets::<Clay>(&path).unwrap(), [Clay::example()]);
    }

    #[test]
    fn stl_has_expected_layout() {
        let mesh = ceramic_geometry::block(10.0, 10.0, 10.0).unwrap();
        let bytes = encode_stl(&mesh, "mm finished");
        assert_eq!(bytes.len(), 84 + 50 * 12);
        assert!(bytes.starts_with(b"Ceraform STL mm finished"));
        assert_eq!(u32::from_le_bytes(bytes[80..84].try_into().unwrap()), 12);
    }

    #[test]
    fn obj_stands_upright_and_keeps_faces_outward() {
        // Z축이 위인 10 × 20 × 30 상자
        let mut mesh = ceramic_geometry::block(10.0, 20.0, 30.0).unwrap();
        for p in &mut mesh.positions {
            *p = [p[0], -p[2], p[1]];
        }
        let volume = mesh.volume();
        let text = encode_obj(&mesh, "컵\nf 1 1 1", "mm finished");
        let numbers = |kind: &str| -> Vec<[f64; 3]> {
            text.lines()
                .filter_map(|line| line.strip_prefix(kind))
                .map(|line| {
                    let all: Vec<f64> = line.split(' ').map(|n| n.parse().unwrap()).collect();
                    all.try_into().unwrap()
                })
                .collect()
        };
        let read = TriangleMesh {
            positions: numbers("v "),
            indices: numbers("f ")
                .iter()
                .map(|f| f.map(|i| i as u32 - 1))
                .collect(),
        };
        let height = |axis: usize| {
            let all = read.positions.iter().map(|p| p[axis]);
            all.clone().fold(f64::MIN, f64::max) - all.fold(f64::MAX, f64::min)
        };
        assert_eq!([height(0), height(1), height(2)], [10.0, 30.0, 20.0]);
        assert!(volume > 0.0 && (read.volume() - volume).abs() < 1e-6);
        assert!(text.lines().any(|line| line == "o 컵 f 1 1 1"));
    }
}
