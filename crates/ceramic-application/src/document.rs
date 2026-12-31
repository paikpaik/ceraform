use crate::feet::{detach, feet_drop};
use crate::lid::fit_lid;
use crate::pierce::{pierce, Spot};
use crate::sculpt::{check, new_id, to_sculpted};
use crate::surface::Bent;
use crate::{build_mesh, build_surface, AppError};
use ceramic_domain::{
    validate_name, BooleanOperation, Clay, DimensionBasis, Firing, Generator, Invalid, Part,
    Project, SceneObject, SculptMesh, Transform, Units, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use uuid::Uuid;

const MAX_UNDO: usize = 200;
const MAX_OBJECTS: usize = 1000;

/// 객체 하나를 놓을 자리.
#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub id: String,
    pub transform: Transform,
}

/// 사용자 편집 하나. 실행 취소도 이 단위로 이루어진다.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
// 편집은 하나씩 만들어 바로 쓰고 버리므로 갈래마다 크기가 달라도 괜찮다.
#[allow(clippy::large_enum_variant)]
pub enum Edit {
    AddObject {
        name: String,
        transform: Transform,
        generator: Generator,
    },
    ReplaceObject {
        object: SceneObject,
    },
    /// 여러 객체의 자리와 방향을 한 번에 바꾼다. 하나라도 놓을 수 없으면 모두 그대로 둔다.
    PlaceObjects {
        places: Vec<Place>,
    },
    DuplicateObject {
        id: String,
    },
    DeleteObject {
        id: String,
    },
    /// 첫 객체를 바탕으로 나머지를 합치거나 뺀다. 같은 연산으로 이미 합친 객체에는 파트를 더한다.
    JoinObjects {
        ids: Vec<String>,
        operation: BooleanOperation,
    },
    /// 객체에 파트 하나를 바로 붙인다. 굽이나 다리면 그 높이만큼 객체를 들어 올린다.
    AddPart {
        id: String,
        part: Part,
    },
    /// 합친 객체를 원본 파트로 되돌린다.
    SeparateObject {
        id: String,
    },
    /// 조각용 메시로 바꾼다. 이미 조각한 객체는 늘어난 곳을 더 잘게 나눈다.
    PrepareSculpt {
        id: String,
        detail_mm: f64,
    },
    /// 표면의 한 점에서 벽 한 겹을 뚫는다. 자리는 객체 자신의 축 기준이다.
    PierceObject {
        id: String,
        point: [f64; 3],
        normal: [f64; 3],
        diameter_mm: f64,
        /// Y축 둘레로 되풀이할 횟수
        repeat: u32,
    },
    /// 기물의 입구에 맞는 뚜껑을 만든다. `lid`를 주면 새로 만드는 대신 그 뚜껑을 다시 맞춘다.
    FitLid {
        vessel: String,
        lid: Option<String>,
    },
    SetClay {
        clay: Clay,
    },
    SetFiring {
        firing: Firing,
    },
    RenameProject {
        name: String,
    },
}

/// 화면에 보내는 문서 상태.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentView {
    pub revision: u64,
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// 열려 있는 프로젝트. 파라미터만 담아 작으므로 실행 취소는 이전 상태를 통째로 보관한다.
pub struct Document {
    project: Project,
    revision: u64,
    undo: Vec<Project>,
    redo: Vec<Project>,
    saved: Project,
    path: Option<PathBuf>,
}

impl Document {
    pub fn new() -> Self {
        Self::start(Clay::example(), Firing::example())
    }

    /// 정해 둔 흙과 가마로 새 프로젝트를 시작한다.
    pub fn start(clay: Clay, firing: Firing) -> Self {
        let project = Project {
            schema_version: SCHEMA_VERSION,
            project_id: Uuid::new_v4().to_string(),
            name: "새 프로젝트".into(),
            units: Units::Millimeters,
            dimension_basis: DimensionBasis::Finished,
            clay,
            firing,
            objects: Vec::new(),
        };
        Self::with(project, None)
    }

    /// 파일에서 읽은 프로젝트를 검사한 뒤 연다.
    pub fn open(project: Project, path: PathBuf) -> Result<Self, AppError> {
        Ok(Self::with(accept(project)?, Some(path)))
    }

    /// 예제에서 새 프로젝트를 시작한다. 고치기 전에는 저장할 것이 없는 상태다.
    pub fn from_example(project: Project) -> Result<Self, AppError> {
        let mut project = accept(project)?;
        project.project_id = Uuid::new_v4().to_string();
        Ok(Self::with(project, None))
    }

    /// 자동 저장한 프로젝트를 저장하지 않은 상태로 연다. `original`은 마지막으로 저장한 내용과 그 위치.
    pub fn recover(
        project: Project,
        original: Option<(Project, PathBuf)>,
    ) -> Result<Self, AppError> {
        let project = accept(project)?;
        let mut document = match original {
            Some((saved, path)) => Self::open(saved, path)?,
            None => Self::new(),
        };
        document.project = project;
        Ok(document)
    }

    fn with(project: Project, path: Option<PathBuf>) -> Self {
        Self {
            saved: project.clone(),
            project,
            revision: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            path,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    /// 새로 만든 뒤로 아무것도 하지 않은 프로젝트인지
    pub fn is_blank(&self) -> bool {
        self.project.objects.is_empty()
            && self.path.is_none()
            && self.undo.is_empty()
            && self.redo.is_empty()
            && !self.is_dirty()
    }

    pub fn is_dirty(&self) -> bool {
        self.project != self.saved
    }

    pub fn object(&self, id: &str) -> Result<&SceneObject, AppError> {
        self.project
            .objects
            .iter()
            .find(|o| o.id == id)
            .ok_or(AppError::ObjectNotFound)
    }

    pub fn view(&self) -> DocumentView {
        DocumentView {
            revision: self.revision,
            project: self.project.clone(),
            path: self.path.clone(),
            dirty: self.is_dirty(),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
        }
    }

    /// `snapshot`을 파일에 쓴 뒤 호출한다. 쓰는 동안 편집이 있었다면 수정됨 상태가 유지된다.
    pub fn mark_saved(&mut self, snapshot: Project, path: PathBuf) {
        self.saved = snapshot;
        self.path = Some(path);
    }

    /// 편집을 적용하고, 새로 만든 객체가 있으면 그 ID를 돌려준다. 실패하면 문서는 그대로다.
    pub fn apply(
        &mut self,
        expected_revision: u64,
        edit: Edit,
    ) -> Result<Option<String>, AppError> {
        self.check_revision(expected_revision)?;
        let mut next = self.project.clone();
        let created = edit_project(&mut next, edit)?;
        if next != self.project {
            self.undo.push(std::mem::replace(&mut self.project, next));
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        Ok(created)
    }

    /// 획 하나로 옮긴 정점을 문서에 남긴다. 그 사이 객체가 바뀌었으면 거부한다.
    pub fn commit_stroke(
        &mut self,
        expected_revision: u64,
        id: &str,
        before: &SculptMesh,
        positions: &[[f32; 3]],
    ) -> Result<SculptMesh, AppError> {
        let mut object = self.object(id)?.clone();
        let Generator::Sculpted { mesh, .. } = &mut object.generator else {
            return Err(AppError::RevisionConflict);
        };
        if mesh != before {
            return Err(AppError::RevisionConflict);
        }
        let next = before.moved(new_id(), positions);
        check(&next)?;
        *mesh = next.clone();
        self.apply(expected_revision, Edit::ReplaceObject { object })?;
        Ok(next)
    }

    pub fn undo(&mut self, expected_revision: u64) -> Result<(), AppError> {
        self.check_revision(expected_revision)?;
        if let Some(previous) = self.undo.pop() {
            self.redo
                .push(std::mem::replace(&mut self.project, previous));
            self.revision += 1;
        }
        Ok(())
    }

    pub fn redo(&mut self, expected_revision: u64) -> Result<(), AppError> {
        self.check_revision(expected_revision)?;
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.project, next));
            self.revision += 1;
        }
        Ok(())
    }

    fn check_revision(&self, expected: u64) -> Result<(), AppError> {
        if expected == self.revision {
            Ok(())
        } else {
            Err(AppError::RevisionConflict)
        }
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// 앞 버전을 지금 버전으로 올리고 내용을 검사한다.
fn accept(mut project: Project) -> Result<Project, AppError> {
    if (1..SCHEMA_VERSION).contains(&project.schema_version) {
        project.schema_version = SCHEMA_VERSION;
    }
    validate_project(&project)?;
    Ok(project)
}

fn edit_project(project: &mut Project, edit: Edit) -> Result<Option<String>, AppError> {
    let index_of = |project: &Project, id: &str| {
        project
            .objects
            .iter()
            .position(|o| o.id == id)
            .ok_or(AppError::ObjectNotFound)
    };
    match edit {
        Edit::AddObject {
            name,
            transform,
            generator,
        } => {
            let object = SceneObject {
                id: Uuid::new_v4().to_string(),
                name: unique_name(project, &name),
                transform,
                generator,
                coats: Vec::new(),
                firing: None,
                mold: None,
                textures: Vec::new(),
                touch: None,
            };
            return insert(project, project.objects.len(), object).map(Some);
        }
        Edit::ReplaceObject { object } => {
            validate_object(&object)?;
            let index = index_of(project, &object.id)?;
            project.objects[index] = object;
        }
        Edit::PlaceObjects { places } => {
            for Place { id, transform } in places {
                transform.validate()?;
                let index = index_of(project, &id)?;
                project.objects[index].transform = transform;
            }
        }
        Edit::DuplicateObject { id } => {
            let index = index_of(project, &id)?;
            let mut copy = project.objects[index].clone();
            copy.id = Uuid::new_v4().to_string();
            copy.name = unique_name(project, &copy.name);
            copy.transform.position[0] += 20.0;
            return insert(project, index + 1, copy).map(Some);
        }
        Edit::DeleteObject { id } => {
            let index = index_of(project, &id)?;
            project.objects.remove(index);
        }
        Edit::JoinObjects { ids, operation } => return join(project, &ids, operation).map(Some),
        Edit::AddPart { id, part } => {
            let index = index_of(project, &id)?;
            let mut object = project.objects[index].clone();
            let before = feet_drop(&object.generator);
            let (trim_inside, mut parts) =
                unwrap(&object.name, object.generator, BooleanOperation::Union);
            parts.push(part);
            object.generator = Generator::Boolean {
                operation: BooleanOperation::Union,
                trim_inside,
                parts,
            };
            let lift = feet_drop(&object.generator) - before;
            object.transform = raised(&object.transform, lift);
            validate_object(&object)?;
            project.objects[index] = object;
        }
        Edit::SeparateObject { id } => {
            let index = index_of(project, &id)?;
            let object = project.objects.remove(index);
            let Generator::Boolean { parts, .. } = object.generator else {
                return Err(AppError::Invalid("합친 객체만 분리할 수 있습니다".into()));
            };
            let mut first = None;
            let body = parts[0].clone();
            let bent = Bent::new(&body.generator, object.touch.as_ref())?;
            let to_body = body.transform.inverse();
            for (i, mut part) in parts.into_iter().enumerate() {
                if i > 0 && matches!(part.generator, Generator::Feet { .. }) {
                    part.transform = detach(&mut part.generator, &body)?;
                } else if i > 0 {
                    // 휜 벽에 붙어 보이던 자리에 그대로 떼어 놓는다.
                    let near = nearest(&part)?;
                    let seen = body.transform.apply(bent.seen(to_body.apply(near)));
                    shift(&mut part.transform, near, seen);
                }
                let restored = SceneObject {
                    id: Uuid::new_v4().to_string(),
                    name: unique_name(project, &part.name),
                    transform: object.transform.compose(&part.transform),
                    generator: part.generator,
                    coats: object.coats.clone(),
                    firing: object.firing.clone(),
                    // 몰드와 문양은 몸통인 첫 파트의 것이다.
                    mold: object.mold.filter(|_| i == 0),
                    textures: if i == 0 {
                        object.textures.clone()
                    } else {
                        Vec::new()
                    },
                    touch: object.touch.filter(|_| i == 0),
                };
                let id = insert(project, index + i, restored)?;
                first.get_or_insert(id);
            }
            return Ok(first);
        }
        Edit::PrepareSculpt { id, detail_mm } => {
            let index = index_of(project, &id)?;
            let generator = project.objects[index].generator.clone();
            project.objects[index].generator = to_sculpted(generator, detail_mm)?;
        }
        Edit::PierceObject {
            id,
            point,
            normal,
            diameter_mm,
            repeat,
        } => {
            let index = index_of(project, &id)?;
            let mut object = project.objects[index].clone();
            let bent = Bent::new(&object.generator, object.touch.as_ref())?;
            let spot = Spot {
                point: bent.plain(point),
                normal,
            };
            object.generator = pierce(&object.name, object.generator, spot, diameter_mm, repeat)?;
            validate_object(&object)?;
            project.objects[index] = object;
        }
        Edit::FitLid { vessel, lid } => {
            let index = index_of(project, &vessel)?;
            let vessel = &project.objects[index];
            let Some(lid) = lid else {
                let (generator, seat) = fit_lid(&vessel.generator, vessel.touch.as_ref(), None)?;
                let object = SceneObject {
                    id: Uuid::new_v4().to_string(),
                    name: unique_name(project, "뚜껑"),
                    transform: vessel.transform.compose(&seat),
                    generator,
                    coats: Vec::new(),
                    firing: None,
                    mold: None,
                    textures: Vec::new(),
                    touch: None,
                };
                return insert(project, index + 1, object).map(Some);
            };
            let old = &project.objects[index_of(project, &lid)?];
            let (generator, seat) = fit_lid(
                &vessel.generator,
                vessel.touch.as_ref(),
                Some(&old.generator),
            )?;
            let object = SceneObject {
                transform: vessel.transform.compose(&seat),
                generator,
                ..old.clone()
            };
            validate_object(&object)?;
            let at = index_of(project, &lid)?;
            project.objects[at] = object;
        }
        Edit::SetClay { clay } => {
            clay.validate()?;
            project.clay = clay;
        }
        Edit::SetFiring { firing } => {
            firing.validate()?;
            project.firing = firing;
        }
        Edit::RenameProject { name } => {
            validate_name(&name)?;
            project.name = name;
        }
    }
    Ok(None)
}

fn join(
    project: &mut Project,
    ids: &[String],
    operation: BooleanOperation,
) -> Result<String, AppError> {
    let unique: HashSet<_> = ids.iter().collect();
    if ids.len() < 2 || unique.len() != ids.len() {
        return Err(AppError::Invalid(
            "서로 다른 파트를 2개 이상 골라 주세요".into(),
        ));
    }
    let mut chosen = Vec::with_capacity(ids.len());
    for id in ids {
        let found = project.objects.iter().find(|o| &o.id == id);
        chosen.push(found.ok_or(AppError::ObjectNotFound)?.clone());
    }
    // 굽을 먼저 골랐어도 기물에 굽을 붙인다.
    if let Some(body) = chosen
        .iter()
        .position(|o| !matches!(o.generator, Generator::Feet { .. }))
    {
        chosen[..=body].rotate_right(1);
    }
    let mut rest = chosen.into_iter();
    let mut base = rest.next().expect("두 개 이상임을 확인했다");
    let (trim_inside, mut parts) = unwrap(&base.name, base.generator, operation);
    let to_base = base.transform.inverse();
    let bent = Bent::new(&parts[0].generator, base.touch.as_ref())?;
    let to_body = parts[0].transform.inverse();
    let from_body = parts[0].transform.clone();
    let mut lift = 0.0;
    let mut added = Vec::new();
    for mut object in rest {
        let mut transform = to_base.compose(&object.transform);
        if let Generator::Feet { plan, .. } = &mut object.generator {
            // 기물을 굽 위로 옮긴다. 붙은 굽은 기물의 바닥을 따라간다.
            lift = transform.position[1];
            transform = Transform::IDENTITY;
            *plan = None;
        }
        let mut part = Part {
            name: object.name,
            transform,
            generator: object.generator,
        };
        if base.touch.is_some() && !matches!(part.generator, Generator::Feet { .. }) {
            // 합친 뒤에 벽과 함께 휘므로, 반듯한 벽에서 같은 데 닿는 자리로 옮겨 둔다.
            let near = nearest(&part)?;
            let plain = from_body.apply(bent.plain(to_body.apply(near)));
            shift(&mut part.transform, near, plain);
        }
        added.push(part);
    }
    if lift.abs() > 1e-6 {
        base.transform = raised(&base.transform, lift);
        for part in &mut added {
            if !matches!(part.generator, Generator::Feet { .. }) {
                part.transform.position[1] -= lift;
            }
        }
    }
    parts.extend(added);

    project
        .objects
        .retain(|o| o.id == base.id || !unique.contains(&o.id));
    let index = project
        .objects
        .iter()
        .position(|o| o.id == base.id)
        .expect("바탕 파트는 남겨 두었다");
    project.objects.remove(index);
    let joined = SceneObject {
        id: Uuid::new_v4().to_string(),
        name: base.name,
        transform: base.transform,
        generator: Generator::Boolean {
            operation,
            trim_inside,
            parts,
        },
        coats: base.coats,
        firing: base.firing,
        mold: base.mold,
        textures: base.textures,
        touch: base.touch,
    };
    insert(project, index, joined)
}

/// 바탕의 축에 가장 가까운 점. 붙인 파트에서는 벽에 닿는 쪽이다.
fn nearest(part: &Part) -> Result<[f64; 3], AppError> {
    let generator = &part.generator;
    let far = |p: &[f64; 3]| p[0].hypot(p[2]);
    let points = build_mesh(generator)?.positions;
    Ok(points
        .into_iter()
        .map(|p| part.transform.apply(p))
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .expect("검증된 메시는 비어 있지 않다"))
}

fn shift(transform: &mut Transform, from: [f64; 3], to: [f64; 3]) {
    for k in 0..3 {
        transform.position[k] += to[k] - from[k];
    }
}

/// 같은 연산으로 합친 객체면 파트를 꺼내고, 아니면 객체를 첫 파트로 삼는다.
fn unwrap(name: &str, generator: Generator, operation: BooleanOperation) -> (bool, Vec<Part>) {
    match generator {
        Generator::Boolean {
            operation: existing,
            trim_inside,
            parts,
        } if existing == operation => (trim_inside, parts),
        generator => (
            true,
            vec![Part {
                name: name.into(),
                transform: Transform::IDENTITY,
                generator,
            }],
        ),
    }
}

/// 객체 자신의 위쪽으로 옮긴 자리
fn raised(transform: &Transform, up: f64) -> Transform {
    transform.compose(&Transform {
        position: [0.0, up, 0.0],
        ..Transform::IDENTITY
    })
}

fn insert(project: &mut Project, index: usize, object: SceneObject) -> Result<String, AppError> {
    validate_object(&object)?;
    if project.objects.len() >= MAX_OBJECTS {
        return Err(AppError::Invalid(
            "객체는 1,000개까지 만들 수 있습니다".into(),
        ));
    }
    let id = object.id.clone();
    project.objects.insert(index, object);
    Ok(id)
}

/// 같은 이름이 있으면 "원통 2"처럼 번호를 붙인다.
fn unique_name(project: &Project, name: &str) -> String {
    let taken = |candidate: &str| project.objects.iter().any(|o| o.name == candidate);
    if !taken(name) {
        return name.into();
    }
    let base = name
        .rsplit_once(' ')
        .filter(|(_, n)| n.parse::<u32>().is_ok())
        .map_or(name, |(base, _)| base);
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| !taken(candidate))
        .expect("빈 번호는 항상 있다")
}

fn validate_object(object: &SceneObject) -> Result<(), AppError> {
    object.validate()?;
    build_surface(&object.generator, &object.textures, object.touch.as_ref())?;
    Ok(())
}

fn validate_project(project: &Project) -> Result<(), AppError> {
    if project.schema_version != SCHEMA_VERSION {
        return Err(AppError::Invalid(format!(
            "지원하지 않는 프로젝트 버전입니다 ({})",
            project.schema_version
        )));
    }
    validate_name(&project.name)?;
    project.clay.validate()?;
    project.firing.validate()?;
    if project.objects.len() > MAX_OBJECTS {
        return Err(Invalid("객체가 너무 많습니다".into()).into());
    }
    let mut ids = HashSet::new();
    for object in &project.objects {
        if object.id.is_empty() || !ids.insert(&object.id) {
            return Err(AppError::Invalid("객체 ID가 비었거나 중복됩니다".into()));
        }
        let checked = object.generator.sculpts().into_iter().try_for_each(check);
        checked
            .and_then(|()| validate_object(object))
            .map_err(|e| AppError::Invalid(format!("'{}' 객체: {e}", object.name)))?;
    }
    Ok(())
}
