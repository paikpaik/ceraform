import { invoke } from "@tauri-apps/api/core";
import { decodeMesh, decodeMoved, type MeshData, type MovedVertices } from "./mesh";
import type {
  Basis,
  Brush,
  Clay,
  DocumentView,
  Edit,
  Generator,
  Inspection,
  PieceSummary,
  Ray,
  ShapeCheck,
  SurfaceHit,
  TemplateFormat,
  TemplateOptions,
  Wheel,
  WheelMeasure,
  WheelSection,
} from "./model";

export const getDocument = () => invoke<DocumentView>("get_document");

// 사용자가 대화상자에서 취소하면 null
export const newProject = () => invoke<DocumentView | null>("new_project");
export const openProject = () => invoke<DocumentView | null>("open_project");
export const saveProject = (choosePath: boolean) =>
  invoke<DocumentView | null>("save_project", { choosePath });

export interface Applied {
  document: DocumentView;
  createdId: string | null;
}

export const applyCommand = (expectedRevision: number, edit: Edit) =>
  invoke<Applied>("apply_command", {
    expectedRevision,
    edit,
  });
export const undo = (expectedRevision: number) => invoke<DocumentView>("undo", { expectedRevision });
export const redo = (expectedRevision: number) => invoke<DocumentView>("redo", { expectedRevision });

export const generateMesh = async (generator: Generator): Promise<MeshData> =>
  decodeMesh(await invoke<ArrayBuffer>("generate_mesh", { generator }));
export const wheelSection = (generator: Wheel) => invoke<WheelSection>("wheel_section", { generator });
/** 잰 치수가 value가 되도록 고친 기물. */
export const fitWheel = (generator: Wheel, measure: WheelMeasure, value: number) =>
  invoke<Wheel>("fit_wheel", { generator, measure, value });
export const inspectObject = (id: string) => invoke<Inspection>("inspect_object", { id });
export const exportStl = (ids: string[], basis: Basis) =>
  invoke<string[]>("export_stl", { ids, basis });

export const checkShape = (id: string) => invoke<ShapeCheck>("check_shape", { id });

export const sculptPick = (id: string, ray: Ray) =>
  invoke<SurfaceHit | null>("sculpt_pick", { id, ray });
/** 표면에 닿지 않으면 null. */
export const sculptBegin = async (id: string, brush: Brush, ray: Ray): Promise<MovedVertices | null> => {
  const buffer = await invoke<ArrayBuffer>("sculpt_begin", { id, brush, ray });
  return buffer.byteLength ? decodeMoved(buffer) : null;
};
export const sculptExtend = async (rays: Ray[]): Promise<MovedVertices> =>
  decodeMoved(await invoke<ArrayBuffer>("sculpt_extend", { rays }));
/** 바뀐 것이 없으면 null. */
export const sculptEnd = (expectedRevision: number) =>
  invoke<Applied | null>("sculpt_end", { expectedRevision });

export const listPieces = (id: string, { basis, seam }: TemplateOptions) =>
  invoke<PieceSummary[]>("list_pieces", { id, basis, seam });
export const exportTemplate = (id: string, format: TemplateFormat, options: TemplateOptions) =>
  invoke<string | null>("export_template", { id, format, ...options });

export const exportSection = (id: string, format: TemplateFormat, { basis, paper }: TemplateOptions) =>
  invoke<string | null>("export_section", { id, basis, format, paper });

export const listClays = () => invoke<Clay[]>("list_clays");
export const saveClay = (clay: Clay) => invoke<Clay>("save_clay", { clay });
export const deleteClay = (presetId: string) => invoke<void>("delete_clay", { presetId });
