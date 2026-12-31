// crates/ceramic-domain, ceramic-application의 직렬화 형식과 짝을 이룬다.

export type Point = [number, number];
export type Vec3 = [number, number, number];
export type Quaternion = [number, number, number, number];

export type Generator =
  | { type: "extrusion"; outline: Point[]; thicknessMm: number }
  | { type: "box"; widthMm: number; depthMm: number; heightMm: number; wallMm: number | null }
  | { type: "cylinder"; diameterMm: number; heightMm: number; wallMm: number | null }
  | Handle
  | Coil
  | Freeform
  | { type: "bowl"; diameterMm: number; heightMm: number; footMm: number; wallMm: number }
  | Wheel
  | Tray
  /** 지름은 바깥에서 잰 값. strainerMm은 거름망 구멍 지름이며 없으면 통째로 뚫는다. */
  | { type: "spout"; path: Point[]; baseMm: number; tipMm: number; wallMm: number; strainerMm: number | null }
  | Feet
  | {
      type: "lid";
      opening: Opening;
      overhangMm: number;
      thicknessMm: number;
      flangeMm: number;
      clearanceMm: number;
      knobMm: number | null;
    }
  | { type: "boolean"; operation: BooleanOperation; trimInside: boolean; parts: Part[] }
  /** mesh는 Rust가 가진 메시의 ID. source는 조각 전의 형상이다. */
  | { type: "sculpted"; source: Generator; mesh: string };

/** 폭과 두께는 경로의 시작에서 잰 값. end가 없으면 끝까지 같고, flareMm은 붙는 자리를 벽과 이어 둥글리는 반지름이다. */
export interface Handle {
  type: "sweep";
  path: Point[];
  widthMm: number;
  thicknessMm: number;
  end: { widthMm: number; thicknessMm: number } | null;
  section: "oval" | "strap" | "groove" | "half";
  flareMm: number;
}

/** 코일을 쌓은 기물. path는 벽 중심선 [반지름, 높이]다. */
export interface Coil {
  type: "coil";
  /** 첫 줄의 중심이 지나는 둘레. 없으면 둥글고, 있으면 path의 첫 점은 가운데에서 +X 쪽 벽까지의 거리다. */
  plan: Plan | null;
  path: Point[];
  /** 첫 줄의 굵기. */
  coilMm: number;
  /** 맨 윗줄의 굵기. 사이는 고르게 바뀐다. null이면 모두 같다. */
  tipMm: number | null;
  /** 굵기를 따로 정한 줄. 번호는 아래에서부터 1로 센다. */
  rows: { row: number; coilMm: number }[];
  baseMm: number;
  /** 코일 자국을 매끈하게 다듬은 면. */
  smoothed: "none" | "inside" | "outside" | "both";
}

/** 고리마다 놓인 점을 매끈하게 지나는 겉면으로 만든 기물. 둥글지 않아도 된다. */
export interface Freeform {
  type: "freeform";
  /** 바닥에서 입구까지. 점은 위에서 볼 때 +X에서 시작해 반시계 방향이고 고리마다 개수가 같다. 맨 아래 고리는 높이가 0이다. */
  rings: Vec3[][];
  /** 벽에 직각으로 잰 바닥 쪽 두께. */
  wallMm: number;
  /** 입구 쪽 두께. 사이는 고르게 바뀐다. null이면 바닥 쪽과 같다. */
  rimMm: number | null;
  floorMm: number;
  /** 안쪽 바닥과 벽 사이를 둥글리는 크기. */
  cornerMm: number;
  /** 날을 세운 점. 없으면 모두 매끈하다. */
  edges?: PointEdge[];
}

/** 한 점에 세운 날. 0은 매끈하고 1은 완전히 꺾인다. 옆 점으로 가며 사라진다. */
export interface PointEdge {
  /** 바닥에서부터 0으로 센 고리. */
  ring: number;
  point: number;
  /** 고리를 따라가는 가로 날. */
  level: number;
  /** 세로줄을 따라가는 세로 날. */
  upright: number;
}

/** 옆에서 본 코일 한 줄. center는 path와 같은 좌표다. */
export interface CoilRowView {
  center: Point;
  diameterMm: number;
}

/** 기물 밑에 붙이는 굽이나 다리. 붙어 있는 동안에는 기물의 바닥을 따라가고, 떼어 내면 plan에 바닥 둘레가 남는다. */
export interface Feet {
  type: "feet";
  plan?: Plan;
  form: FeetForm;
  heightMm: number;
  /** 바닥 둘레에서 안으로 들인 거리. 음수면 밖으로 내민다. */
  insetMm: number;
  /** 아래로 갈수록 바깥으로 벌어지는 각도. */
  leanDeg: number;
  flareMm: number;
  turnDeg: number;
}

export type FeetForm =
  /** 둘레를 따라 두른 굽. notches는 땅 쪽을 따낸 자리다. */
  | { type: "ring"; widthMm: number; notches: { count: number; widthMm: number; heightMm: number } | null }
  /** widthMm은 기물 쪽, tipMm은 땅 쪽의 굵기나 폭. thicknessMm은 판에만 쓴다. */
  | {
      type: "legs";
      shape: "round" | "slab" | "ball";
      count: number;
      widthMm: number;
      tipMm: number;
      thicknessMm: number;
    };

/** 위에서 본 판 기물의 입구 둘레. */
export type Plan =
  | { type: "polygon"; sides: number; diameterMm: number; cornerMm: number }
  | { type: "rectangle"; widthMm: number; depthMm: number; cornerMm: number }
  | { type: "ellipse"; widthMm: number; depthMm: number }
  /** 점은 [x, z]. */
  | { type: "drawn"; outline: Point[]; cornerMm: number };

/** 칸 하나를 둘로 나눈다. 뒤쪽이나 왼쪽 칸이 번호를 지키고 나머지가 새 번호를 받는다. */
export interface Cut {
  /** 0부터 센 칸 번호. */
  cell: number;
  /** 0이면 좌우로, 90이면 앞뒤로 뻗는다. */
  angleDeg: number;
  /** 가운데에서 떨어진 거리. 앞쪽이나 오른쪽이 양수다. */
  atMm: number;
}

export interface Dividers {
  /** 바닥 밑에서 칸막이 윗면까지. */
  heightMm: number;
  thicknessMm: number;
  cornerMm: number;
  cuts: Cut[];
}

/** 판을 잘라 세운 기물. */
export interface Tray {
  type: "tray";
  plan: Plan;
  heightMm: number;
  /** 양수면 위로 갈수록 벌어진다. */
  leanDeg: number;
  wallMm: number;
  floorMm: number;
  lipMm: number;
  filletMm: number;
  edgeMm: number;
  dividers: Dividers | null;
}

/** 위에서 본 판 기물. 점은 [x, z]이고 완성 크기다. */
export interface TrayView {
  rim: Point[];
  cells: { outline: Point[]; capacityMl: number }[];
  /** 칸막이마다 가운데 선의 두 끝. */
  cuts: [Point, Point][];
}

/** 물레 기물. 점은 [반지름, 높이]이며 아래에서 위로 간다. */
export interface Wheel {
  type: "wheel";
  /** 굽을 깎기 전의 바깥 선. */
  outer: Point[];
  /** 직접 고친 안쪽 선. 없으면 두께로 만든다. */
  inner: Point[] | null;
  wallMm: number;
  floorMm: number;
  cornerMm: number;
  foot: { diameterMm: number; widthMm: number; heightMm: number } | null;
  /** roundness: 0 평평함, 1 반원. tiltDeg: 양수면 안쪽이 높다. */
  lip: { roundness: number; tiltDeg: number };
  /** 단면을 따온 사진. 형상에는 영향을 주지 않는다. */
  photo?: Photo | null;
}

export type Matrix = [number, number, number, number, number, number];

export interface Photo {
  /** Rust가 가진 JPEG의 ID. */
  image: string;
  /** 사진의 픽셀을 [반지름, 높이](mm)로 옮기는 행렬. */
  matrix: Matrix;
}

/** 자로 잰 치수의 종류. */
export type KnownSize = "height" | "rim" | "widest";

export interface PhotoOptions {
  /** 0에서 1. 클수록 배경과 비슷한 부분도 기물로 본다. */
  sensitivity: number;
  /** [x, y, 너비, 높이] 픽셀 */
  crop: [number, number, number, number] | null;
  known: KnownSize;
  valueMm: number;
}

export interface PhotoDraft {
  wheel: Wheel;
  matrix: Matrix;
  section: WheelSection;
  notes: string[];
}

export type WheelMeasure = "height" | "rim" | "belly" | "base";

/** 물레 기물의 실제 단면과 잰 치수. */
export interface WheelSection {
  profile: Point[];
  inner: Point[];
  heightMm: number;
  rimMm: number;
  belly: { diameterMm: number; heightMm: number } | null;
  baseMm: number;
  floorMm: number;
}

/** 뚜껑을 끼울 입구의 안쪽 크기. */
export type Opening =
  | { type: "round"; diameterMm: number }
  | { type: "rectangle"; widthMm: number; depthMm: number };

export type BooleanOperation = "union" | "difference";

/** 합친 객체 안에 보존된 원본. 배치는 합친 객체 기준이다. */
export type Part = Omit<SceneObject, "id" | "coats" | "firing" | "mold" | "textures" | "touch">;

export interface Transform {
  position: Vec3;
  rotationQuaternion: Quaternion;
}

export interface SceneObject {
  id: string;
  name: string;
  transform: Transform;
  generator: Generator;
  /** 먼저 입힌 것부터. 뒤의 것이 위에 덮인다. */
  coats: Coat[];
  /** null이면 프로젝트의 소성을 따른다. */
  firing: Firing | null;
  /** 이 기물을 떠내는 석고 몰드. */
  mold: Mold | null;
  /** 몸통 표면에 차례로 새기는 문양. */
  textures: Texture[];
  /** 기물 전체를 흐트러뜨리는 손맛. null이면 반듯하다. */
  touch: Touch | null;
}

/** 바깥 크기는 그대로 두고 벽과 입구를 휜다. */
export interface Touch {
  /** 벽이 안팎으로 가장 많이 휘는 거리. */
  swayMm: number;
  /** 입구의 가장 높은 곳과 낮은 곳의 차이. */
  rimMm: number;
  /** 코일 줄이 들쭉날쭉한 정도. 0에서 1. 코일 기물에만 듣는다. */
  coil: number;
  /** 바꾸면 같은 세기로 다른 모양이 나온다. */
  seed: number;
}

/** 그 기물에서 휠 수 있는 가장 큰 값. */
export type TouchLimits = Pick<Touch, "swayMm" | "rimMm">;

/** 표면에 찍거나 긋거나 눌러 남기는 문양. */
export interface Texture {
  pattern: Pattern;
  depthMm: number;
  side: "outside" | "inside";
  /** 옆면을 따라 두르거나 위에서 덮는다. */
  lay: "around" | "over";
  /** 두를 때 아래에서 띄우는 거리. 둥근 기물의 안쪽은 바닥 가운데에서 잰다. */
  lowMm: number;
  /** 두를 때는 입구, 덮을 때는 가장자리에서 띄우는 거리. */
  highMm: number;
}

export type Pattern =
  | {
      type: "stamp";
      motif: Motif;
      sizeMm: number;
      columns: number;
      rows: number;
      stagger: boolean;
      turnDeg: number;
      raised: boolean;
    }
  | { type: "comb"; angleDeg: number; spacingMm: number; waveMm: number; wavelengthMm: number; loose: number }
  | { type: "cloth"; angleDeg: number; spacingMm: number; loose: number }
  | { type: "fingers"; sizeMm: number; loose: number; seed: number };

/** `pixels`는 96×96칸의 눌리는 정도를 두 자리 16진수로 이어 쓴 것. */
export type Motif = { type: "dot" | "ring" | "square" | "flower" | "leaf" } | { type: "image"; pixels: string };

/** 석고 몰드의 설정. 치수는 수축을 적용하지 않은 실제 크기다. */
export interface Mold {
  outside: "block" | "round";
  plasterMm: number;
  /** 정렬 키의 밑면 지름. */
  keyMm: number;
  /** 입구 위에 흙물을 더 채우는 공간. 0이면 없다. */
  spareMm: number;
  spareDeg: number;
  /** 바닥이 평평한 기물에도 바닥 파트를 따로 만든다. */
  basePart: boolean;
  /** 굽 안쪽 석고의 빼기 각도. */
  draftDeg: number;
}

/** 저장할 것. 석고 파트이거나, 그 파트를 부어 만드는 거푸집이다. */
export type MoldOutput = { kind: "plaster" } | { kind: "form"; bedMm: number };
export type MoldKind = MoldOutput["kind"];

/** 화면에 보일 조각 하나. form은 `MoldReport.forms`의 순서와 그 안에서 나눈 조각의 순서다. */
export type MoldShape = { kind: "plaster"; index: number } | { kind: "form"; index: number; print: number; bedMm: number };

export interface MoldPiece {
  name: string;
  size: Size;
}

/** 거푸집 조각 하나와, 프린터에 맞게 나눈 조각들. 나누지 않았으면 하나다. */
export interface MoldForm extends MoldPiece {
  /** at은 나누기 전 자리의 [x, z]. */
  prints: { size: Size; at: Point }[];
}

export interface MoldReport {
  parts: MoldPiece[];
  forms: MoldForm[];
  slipMl: number;
  plasterCm3: number;
  /** 떠낸 기물의 목표 두께(성형 크기). */
  wallMm: number | null;
  /** 파트가 닫혀 있고 빈틈없이 맞물리는지. */
  sound: boolean;
  /** 거푸집에 부으면 몰드 파트와 같은 모양이 나오는지. */
  formSound: boolean;
  /** 프린터에 맞게 나눌 수 없는 이유. 이때 forms는 나누지 않은 조각이다. */
  formProblem: string | null;
  section: MoldSection;
}

/** 회전축을 지나는 몰드 단면. 점은 [축에서의 거리, 높이]. */
export interface MoldSection {
  cavity: Point[];
  halfWidthMm: number;
  heightMm: number;
  /** 기물의 바닥이 놓이는 높이. */
  floorMm: number;
  /** 떠낸 뒤 입구를 잘라 낼 높이. */
  trimMm: number;
  hasBase: boolean;
  keys: Point[];
  keyMm: number;
}

/** 산화물의 무게 비율(%). 100에서 모자란 만큼은 굽는 동안 날아간다. */
export type Oxides = Record<string, number>;

export interface Material {
  name: string;
  oxides: Oxides;
  /** 분석값의 출처. */
  note: string;
}

export interface Ingredient {
  material: Material;
  amount: number;
}

/** 유약 배합. 원료의 분석값을 함께 담아 파일만으로 다시 계산할 수 있다. */
export interface Recipe {
  /** 합을 100으로 보는 기본 배합. */
  base: Ingredient[];
  /** 기본 배합 100에 더하는 양(외할 %). */
  additions: Ingredient[];
}

/** 실제로 구운 시편. */
export interface Sample {
  /** 굽기 전 유약 두께. */
  thicknessMm: number;
  /** #rrggbb */
  color: string;
  /** 시편의 유약 없는 흙 색. #rrggbb */
  clayColor: string;
  firing: Firing;
  /** 다른 배합에서 빌려 온 시편이면 그 유약. 없으면 이 배합을 구운 것이다. */
  of?: { name: string; recipe: Recipe };
}

/** 배합과 소성에서 모습을 계산하는 유약. */
export interface MixedGlaze {
  name: string;
  recipe: Recipe;
  samples: Sample[];
}

/** 구운 모습을 직접 정한 유약. 비율은 모두 0에서 1. */
export interface PlainGlaze {
  name: string;
  /** #rrggbb */
  color: string;
  gloss: number;
  /** 0이면 아래가 그대로 비치고 1이면 가린다. */
  opacity: number;
  /** 모서리에서 얇아져 아래가 드러나는 정도. */
  breaking: number;
  /** 철 반점. */
  speckle: number;
  /** 빙렬. */
  crackle: number;
}

export type Glaze = MixedGlaze | PlainGlaze;

export type Atmosphere = "oxidation" | "neutral" | "lightReduction" | "reduction" | "heavyReduction";

export interface Firing {
  name: string;
  peakC: number;
  atmosphere: Atmosphere;
  /** 최고 온도를 유지하는 시간. */
  holdMinutes: number;
  cooling: "fast" | "normal" | "slow";
  /** 이 가마에서 구울 때마다 콘으로 확인한 열. */
  cones?: ConeRecord[];
}

/** 한 번 구운 기록. 자리마다 알맞게 누운 콘을 적는다. */
export interface ConeRecord {
  /** 2026-12-31 */
  date: string;
  /** 그때 맞춘 최고 온도와 유지 시간. */
  peakC: number;
  holdMinutes: number;
  top: string | null;
  middle: string | null;
  bottom: string | null;
}

/** 시유한 두께를 정하는 방법. 두께는 굽기 전 유약 층이다. */
export type Layer =
  | { type: "dip"; specificGravity: number; seconds: number; times: number }
  | { type: "measured"; thicknessMm: number };

export type CoatArea = "all" | "outside" | "inside";

/** 유약 한 겹. 높이는 객체의 가장 낮은 곳에서 잰다. */
export interface Coat {
  glaze: Glaze;
  area: CoatArea;
  fromMm: number;
  /** null이면 끝까지. */
  toMm: number | null;
  dripMm: number;
  /** 굽 안쪽이나 뚜껑 밑면에도 입히는지. */
  underside: boolean;
  /** 아래 끝을 안쪽에도 적용하는지. 아니면 안쪽은 바닥까지 입힌다. */
  levelInside: boolean;
  /** 배합으로 만든 유약의 두께. */
  layer: Layer;
}

export interface Clay {
  presetId: string | null;
  name: string;
  dryingRate: number;
  firingRate: number;
  densityGPerCm3: number;
  /** 유약 없이 구운 색. #rrggbb */
  firedColor: string;
  /** 열팽창 계수(×10⁻⁶/K, 20–400℃). 유약과 견주어 빙렬을 짐작한다. */
  expansion: number;
  source: "example" | "measured";
}

export interface Project {
  projectId: string;
  name: string;
  clay: Clay;
  firing: Firing;
  objects: SceneObject[];
}

export interface DocumentView {
  revision: number;
  project: Project;
  path: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
}

/** 객체 하나를 놓을 자리. */
export interface Place {
  id: string;
  transform: Transform;
}

export type Edit =
  | { type: "addObject"; name: string; transform: Transform; generator: Generator }
  | { type: "replaceObject"; object: SceneObject }
  /** 여러 객체의 자리를 한 번에 바꾼다. 실행 취소도 한 번이다. */
  | { type: "placeObjects"; places: Place[] }
  | { type: "duplicateObject"; id: string }
  | { type: "deleteObject"; id: string }
  | { type: "joinObjects"; ids: string[]; operation: BooleanOperation }
  /** 굽이나 다리면 그 높이만큼 객체를 들어 올린다. */
  | { type: "addPart"; id: string; part: Part }
  | { type: "separateObject"; id: string }
  | { type: "prepareSculpt"; id: string; detailMm: number }
  /** 자리는 객체 자신의 축 기준이다. */
  | { type: "pierceObject"; id: string; point: Vec3; normal: Vec3; diameterMm: number; repeat: number }
  /** lid가 null이면 새 뚜껑을 만든다. */
  | { type: "fitLid"; vessel: string; lid: string | null }
  | { type: "setClay"; clay: Clay }
  | { type: "setFiring"; firing: Firing }
  | { type: "renameProject"; name: string };

export type Basis = "finished" | "forming";

export interface Size {
  width: number;
  height: number;
  depth: number;
}

export interface Inspection {
  finished: Size;
  forming: Size;
  finishedVolumeCm3: number;
  formingVolumeCm3: number;
  /** 준비할 젖은 점토. 코일은 눌러 붙이기 전 부피로 센다. */
  clayVolumeCm3: number;
  clayMassG: number;
  capacityMl: number | null;
  /** 입구보다 낮은 곳에서 넘치면 바닥에서 잰 그 높이. */
  spillsAtMm: number | null;
  coils: { diametersMm: number[]; lengthsMm: number[] } | null;
  /** 사방이 막힌 빈 공간의 수. */
  trappedVoids: number;
  /** 이만큼 기울면 넘어진다. 붙인 굽과 다리가 없으면 null. */
  tipsAtDeg: number | null;
}

export type SculptTool = "pinch" | "push" | "pull" | "build" | "paddle" | "smooth";

export interface Brush {
  tool: SculptTool;
  radiusMm: number;
  depthMm: number;
  minWallMm: number;
  /** 객체의 Y축 둘레로 되풀이할 횟수. */
  repeat: number;
  invert: boolean;
}

/** 객체 자신의 축 기준 광선. */
export interface Ray {
  origin: Vec3;
  direction: Vec3;
}

export interface SurfaceHit {
  point: Vec3;
  normal: Vec3;
}

export interface ShapeCheck {
  thinnestMm: number | null;
  thinnestHeightMm: number | null;
  selfIntersecting: boolean;
  /** 젖은 흙으로 섰을 때의 어림. 벽을 세운 기물이 아니면 null. */
  stand: StandCheck | null;
}

/** 몸통의 단면에서 잰 성형 크기. */
export interface StandCheck {
  thickestMm: number;
  thickestHeightMm: number;
  /** 입술을 뺀 벽에서 가장 얇은 두께. */
  thinnestMm: number;
  /** load가 1을 넘으면 제 무게로 처지기 쉽다. */
  droop: { heightMm: number; reachMm: number; inward: boolean; load: number } | null;
}

export interface PieceSummary {
  name: string;
  count: number;
  round: boolean;
  widthMm: number;
  heightMm: number;
  thicknessMm: number;
  note: string | null;
  /** 위에서 본 다각형. 둥근 조각이면 비어 있다. */
  outline: Point[];
}

export type Seam = { type: "butt" } | { type: "miter" } | { type: "overlap"; widthMm: number };
export type TemplateFormat = "pdf" | "svg";
/** 몸통에 붙이거나 뚫는 것. 똑같은 것은 count로 센다. 치수는 모두 성형 크기다. */
export type Attached = { name: string; count: number } & (
  /** 폭과 두께, 붙는 두 자리의 높이(낮은 쪽부터). */
  | { type: "handle"; lengthMm: number; startMm: Point; endMm: Point; atMm: Point }
  | { type: "spout"; lengthMm: number; baseMm: number; tipMm: number; wallMm: number; atMm: number }
  | { type: "ring"; widthMm: number; heightMm: number }
  | { type: "legs"; shape: "round" | "slab" | "ball"; legs: number; widthMm: number; tipMm: number; thicknessMm: number; heightMm: number }
  | { type: "hole"; diameterMm: number }
  | { type: "other"; size: Size; cut: boolean }
);

/** 작업 지시서에 적을, 빚고 유약을 입히는 데 필요한 값. 치수는 성형 크기다. */
export interface Making {
  inspection: Inspection;
  /** 가장 얇은 곳과 두꺼운 곳. */
  wallMm: Point | null;
  floorMm: number | null;
  attached: Attached[];
  /** 유약마다 초벌 기물에서 덮는 넓이. */
  coatCm2: number[];
  pieces: PieceSummary[];
}

export interface Fact {
  label: string;
  /** 줄바꿈을 그대로 지킨다. */
  value: string;
  strong?: boolean;
}
export type SheetBlock =
  | { type: "facts"; rows: Fact[] }
  /** check이면 줄마다 표시할 네모를 그린다. */
  | { type: "table"; head: string[]; rows: string[][]; foot?: string[]; check?: boolean }
  | { type: "list"; columns: number; items: string[] }
  | { type: "heading"; text: string }
  | { type: "note"; text: string };
export interface SheetTopic {
  title: string;
  note?: string;
  blocks: SheetBlock[];
}
/** 작업 지시서 한 장. 단면 그림은 Rust가 더한다. */
export interface Sheet {
  title: string;
  about: string[];
  /** base64로 적은 JPEG. */
  picture: string | null;
  columns: [SheetTopic[], SheetTopic[]];
  /** 두 단 가운데 더 짧은 쪽에 잇는 것. */
  rest: SheetTopic[];
}

export type Paper = "a4" | "a3";

export interface TemplateOptions {
  basis: Basis;
  seam: Seam;
  paper: Paper;
}
