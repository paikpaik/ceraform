// crates/ceramic-domain, ceramic-application의 직렬화 형식과 짝을 이룬다.

export type Point = [number, number];
export type Vec3 = [number, number, number];
export type Quaternion = [number, number, number, number];

export type Generator =
  | { type: "extrusion"; outline: Point[]; thicknessMm: number }
  | { type: "box"; widthMm: number; depthMm: number; heightMm: number; wallMm: number | null }
  | { type: "cylinder"; diameterMm: number; heightMm: number; wallMm: number | null }
  | { type: "sweep"; path: Point[]; widthMm: number; thicknessMm: number };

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
  clayMassG: number;
  capacityMl: number | null;
}
