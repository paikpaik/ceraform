import { invoke } from "@tauri-apps/api/core";
import { decodeMesh, type MeshData } from "./mesh";
import type {
  Basis,
  Clay,
  DocumentView,
  Edit,
  Generator,
  Inspection,
  PieceSummary,
  TemplateFormat,
  TemplateOptions,
} from "./model";

export const getDocument = () => invoke<DocumentView>("get_document");

// 사용자가 대화상자에서 취소하면 null
export const newProject = () => invoke<DocumentView | null>("new_project");
export const openProject = () => invoke<DocumentView | null>("open_project");
export const saveProject = (choosePath: boolean) =>
  invoke<DocumentView | null>("save_project", { choosePath });

export const applyCommand = (expectedRevision: number, edit: Edit) =>
  invoke<{ document: DocumentView; createdId: string | null }>("apply_command", {
    expectedRevision,
    edit,
  });
export const undo = (expectedRevision: number) => invoke<DocumentView>("undo", { expectedRevision });
export const redo = (expectedRevision: number) => invoke<DocumentView>("redo", { expectedRevision });

export const generateMesh = async (generator: Generator): Promise<MeshData> =>
  decodeMesh(await invoke<ArrayBuffer>("generate_mesh", { generator }));
export const inspectObject = (id: string) => invoke<Inspection>("inspect_object", { id });
export const exportStl = (ids: string[], basis: Basis) =>
  invoke<string[]>("export_stl", { ids, basis });

export const listPieces = (id: string, { basis, seam }: TemplateOptions) =>
  invoke<PieceSummary[]>("list_pieces", { id, basis, seam });
export const exportTemplate = (id: string, format: TemplateFormat, options: TemplateOptions) =>
  invoke<string | null>("export_template", { id, format, ...options });

export const listClays = () => invoke<Clay[]>("list_clays");
export const saveClay = (clay: Clay) => invoke<Clay>("save_clay", { clay });
export const deleteClay = (presetId: string) => invoke<void>("delete_clay", { presetId });
