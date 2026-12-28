// crates/ceramic-domain, ceramic-application의 직렬화 형식과 짝을 이룬다.

export type Point = [number, number];
export type Vec3 = [number, number, number];
export type Quaternion = [number, number, number, number];

export type Generator =
  | { type: "extrusion"; outline: Point[]; thicknessMm: number }
  | { type: "box"; widthMm: number; depthMm: number; heightMm: number; wallMm: number | null }
  | { type: "cylinder"; diameterMm: number; heightMm: number; wallMm: number | null }
  | { type: "sweep"; path: Point[]; widthMm: number; thicknessMm: number }
  | { type: "coil"; path: Point[]; coilMm: number; baseMm: number; smoothed: boolean }
  | { type: "boolean"; operation: BooleanOperation; trimInside: boolean; parts: Part[] }
  /** mesh는 Rust가 가진 메시의 ID. source는 조각 전의 형상이다. */
  | { type: "sculpted"; source: Generator; mesh: string };

export type BooleanOperation = "union" | "difference";

/** 합친 객체 안에 보존된 원본. 배치는 합친 객체 기준이다. */
export type Part = Omit<SceneObject, "id">;

export interface Transform {
  position: Vec3;
  rotationQuaternion: Quaternion;
}

export interface SceneObject {
  id: string;
  name: string;
  transform: Transform;
  generator: Generator;
}

export interface Clay {
  presetId: string | null;
  name: string;
  dryingRate: number;
  firingRate: number;
  densityGPerCm3: number;
  source: "example" | "measured";
}

export interface Project {
  name: string;
  clay: Clay;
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

export type Edit =
  | { type: "addObject"; name: string; transform: Transform; generator: Generator }
  | { type: "replaceObject"; object: SceneObject }
  | { type: "duplicateObject"; id: string }
  | { type: "deleteObject"; id: string }
  | { type: "joinObjects"; ids: string[]; operation: BooleanOperation }
  | { type: "separateObject"; id: string }
  | { type: "prepareSculpt"; id: string; detailMm: number }
  | { type: "setClay"; clay: Clay }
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
  coils: { diameterMm: number; lengthsMm: number[] } | null;
  /** 사방이 막힌 빈 공간의 수. */
  trappedVoids: number;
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
}

export interface PieceSummary {
  name: string;
  count: number;
  round: boolean;
  widthMm: number;
  heightMm: number;
  thicknessMm: number;
  note: string | null;
}

export type Seam = { type: "butt" } | { type: "miter" } | { type: "overlap"; widthMm: number };
export type TemplateFormat = "pdf" | "svg";
export type Paper = "a4" | "a3";

export interface TemplateOptions {
  basis: Basis;
  seam: Seam;
  paper: Paper;
}
