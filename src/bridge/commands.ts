import { Channel, invoke } from "@tauri-apps/api/core";
import type { Line } from "../features/chat/talk";
import { decodeMesh, decodeMoved, type MeshData, type MovedVertices } from "./mesh";
import type {
  Coil,
  CoilRowView,
  Basis,
  Brush,
  Clay,
  DocumentView,
  Edit,
  Firing,
  Freeform,
  Generator,
  Glaze,
  Inspection,
  Making,
  Material,
  Mold,
  MoldOutput,
  MoldReport,
  MoldShape,
  PhotoDraft,
  PhotoOptions,
  PieceSummary,
  Ray,
  Seam,
  ShapeCheck,
  Sheet,
  SurfaceHit,
  TemplateFormat,
  TemplateOptions,
  Tray,
  Texture,
  Touch,
  Vec3,
  TouchLimits,
  TrayView,
  Wheel,
  WheelMeasure,
  WheelSection,
} from "./model";

/** 대화에서 온 요청. */
export interface ChatCall {
  id: number;
  tool: string;
  arguments: Record<string, unknown>;
}
/** MCP 도구 결과 형식. */
export interface ChatResult {
  content: ({ type: "text"; text: string } | { type: "image"; data: string; mimeType: string })[];
  isError?: boolean;
}
export interface ChatSetup {
  /** Claude Code에 등록하는 명령. */
  command: string;
  /** Claude Desktop이 없으면 null. */
  desktopConnected: boolean | null;
}
export const chatReady = () => invoke<void>("chat_ready");
export const chatReply = (id: number, result: ChatResult) => invoke<void>("chat_reply", { id, result });
export const chatSetup = () => invoke<ChatSetup>("chat_setup");
export const connectClaudeDesktop = () => invoke<ChatSetup>("connect_claude_desktop");

/** 이 컴퓨터에 설치된 Claude Code. */
export interface ChatAccount {
  installed: boolean;
  loggedIn: boolean;
}
export const chatAccount = () => invoke<ChatAccount>("chat_account");
export const chatLogin = () => invoke<void>("chat_login");
/** 답은 한 줄씩 `onLine`으로 오고, `closed`가 마지막이다. */
export const chatSend = (message: string, photos: string[], session: string | null, onLine: (line: Line) => void) => {
  const lines = new Channel<Line>();
  lines.onmessage = onLine;
  return invoke<void>("chat_send", { message, photos, session, lines });
};
export const chatStop = () => invoke<void>("chat_stop");
export const loadTalks = (project: string) => invoke<unknown>("load_talks", { project });
export const saveTalks = (project: string, talks: unknown) => invoke<void>("save_talks", { project, talks });

export const getDocument = () => invoke<DocumentView>("get_document");

// 사용자가 대화상자에서 취소하면 null
export const newProject = () => invoke<DocumentView | null>("new_project");
/** 앱에 담긴 예제를 새 프로젝트로 연다. */
export const openExample = (id: string) => invoke<DocumentView | null>("open_example", { id });
export const openProject = () => invoke<DocumentView | null>("open_project");
export const saveProject = (choosePath: boolean) =>
  invoke<DocumentView | null>("save_project", { choosePath });

/** 앱이 갑자기 꺼져서 남은 작업. */
export interface Leftover {
  id: string;
  name: string;
  objects: number;
  /** 고치고 있던 파일. 저장한 적이 없으면 null. */
  original: string | null;
  /** 1970년부터의 밀리초. */
  savedAt: number;
}
export const listLeftovers = () => invoke<Leftover[]>("list_leftovers");
/** 저장하지 않은 작업을 버리지 않기로 하면 null. */
export const recoverLeftover = (id: string) => invoke<DocumentView | null>("recover_leftover", { id });
export const deleteLeftover = (id: string) => invoke<void>("delete_leftover", { id });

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

/** areas면 유약을 입힐 자리의 구분도 함께 받는다. */
export const generateMesh = async (generator: Generator, textures: Texture[] = [], touch: Touch | null = null, areas = false): Promise<MeshData> =>
  decodeMesh(await invoke<ArrayBuffer>("generate_mesh", { generator, textures, touch, areas }));
/** 손맛을 준 표면 위에서 그 점들이 놓이는 자리. */
export const touchedPoints = (generator: Generator, touch: Touch, points: Vec3[]) => invoke<Vec3[]>("touched_points", { generator, touch, points });
export const touchLimits = (generator: Generator) => invoke<TouchLimits>("touch_limits", { generator });
export const wheelSection = (generator: Wheel) => invoke<WheelSection>("wheel_section", { generator });
export const trayView = (generator: Tray) => invoke<TrayView>("tray_view", { generator });
export const coilView = (generator: Coil) => invoke<CoilRowView[]>("coil_view", { generator });
/** 겉모양과 두께를 이어받은 자유형 기물. */
export const intoFreeform = (generator: Generator) => invoke<Freeform>("into_freeform", { generator });
/** 잰 치수가 value가 되도록 고친 기물. */
export const fitWheel = (generator: Wheel, measure: WheelMeasure, value: number) =>
  invoke<Wheel>("fit_wheel", { generator, measure, value });
/** 두께나 입술만 바꿨으면 높이와 지름을 바꾸기 전과 같게 맞춘다. 만들 수 없는 모양이면 그대로 돌려주어 문서가 까닭을 알리게 한다. */
export const keepWheelSizes = (before: Wheel, after: Wheel) =>
  invoke<Wheel>("keep_wheel_sizes", { before, after }).catch(() => after);

/** 해독한 사진을 보내 둔다. 이후 tracePhoto는 이 사진에서 윤곽을 찾는다. */
export const loadPhoto = ({ width, height, data }: ImageData) => {
  const body = new Uint8Array(8 + data.length);
  new Uint32Array(body.buffer, 0, 2).set([width, height]);
  body.set(data, 8);
  return invoke<void>("load_photo", body);
};
export const tracePhoto = (options: PhotoOptions) => invoke<PhotoDraft>("trace_photo", { options });
/** 단면 뒤에 깔 JPEG를 맡기고 ID를 받는다. */
export const keepPhoto = async (jpeg: Blob) =>
  invoke<string>("keep_photo", new Uint8Array(await jpeg.arrayBuffer()));
export const photoImage = async (id: string) =>
  new Blob([await invoke<ArrayBuffer>("photo_image", { id })], { type: "image/jpeg" });

export const inspectObject = (id: string) => invoke<Inspection>("inspect_object", { id });
export type ModelFormat = "stl" | "obj";
export const exportModel = (ids: string[], basis: Basis, format: ModelFormat) =>
  invoke<string[]>("export_model", { ids, basis, format });

export const moldMesh = async (generator: Generator, mold: Mold, clay: Clay, shape: MoldShape): Promise<MeshData> =>
  decodeMesh(await invoke<ArrayBuffer>("mold_mesh", { generator, mold, clay, shape }));
export const moldReport = (generator: Generator, mold: Mold, clay: Clay, bedMm: number) =>
  invoke<MoldReport>("mold_report", { generator, mold, clay, bedMm });
export const exportMold = (id: string, output: MoldOutput, format: ModelFormat) =>
  invoke<string[]>("export_mold", { id, output, format });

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

export const getMaking = (id: string, seam: Seam) => invoke<Making>("making", { id, seam });
export interface SheetRequest {
  id: string;
  sheet: Sheet;
}
/** 저장할 것과 똑같은 미리보기. 장마다 SVG 하나. */
export const worksheetPages = (sheets: SheetRequest[]) => invoke<string[]>("worksheet_pages", { sheets });
/** 취소하면 null. */
export const saveWorksheet = (name: string, sheets: SheetRequest[]) => invoke<string | null>("save_worksheet", { name, sheets });

export const listClays = () => invoke<Clay[]>("list_clays");
export const saveClay = (clay: Clay) => invoke<Clay>("save_clay", { clay });
export const deleteClay = (presetId: string) => invoke<void>("delete_clay", { presetId });

export const listGlazes = () => invoke<Glaze[]>("list_glazes");
/** 이름이 같으면 바꾼다. 바뀐 목록을 돌려준다. */
export const saveGlaze = (glaze: Glaze) => invoke<Glaze[]>("save_glaze", { glaze });
export const deleteGlaze = (name: string) => invoke<Glaze[]>("delete_glaze", { name });

export const listMaterials = () => invoke<Material[]>("list_materials");
export const saveMaterial = (material: Material) => invoke<Material[]>("save_material", { material });
export const deleteMaterial = (name: string) => invoke<Material[]>("delete_material", { name });

export const listFirings = () => invoke<Firing[]>("list_firings");
export const saveFiring = (firing: Firing) => invoke<Firing[]>("save_firing", { firing });
export const deleteFiring = (name: string) => invoke<Firing[]>("delete_firing", { name });

/** 이미 있는 이름이면 거부된다. */
export const renameItem = (shelf: "glaze" | "material" | "firing", name: string, to: string) =>
  invoke<void>("rename_item", { shelf, name, to });

/** 작품이 아니라 작업자에게 딸린 설정. */
export interface Settings {
  /** 정하지 않았으면 빈 글. */
  author: string;
  /** 새 작품의 흙과 가마. null이면 예시 값. */
  clay: Clay | null;
  firing: Firing | null;
}
export const getSettings = () => invoke<Settings>("get_settings");
/** 지금 작품이 비어 있으면 새 흙과 가마로 다시 시작한다. */
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });

/** 취소하면 null. */
export const saveBackup = (day: string) => invoke<string | null>("save_backup", { day });
export interface Restored {
  added: number;
  /** 이름이 겹쳐 바꿔 더한 것의 새 이름. */
  renamed: string[];
  same: number;
}
/** 취소하면 null. */
export const restoreBackup = () => invoke<Restored | null>("restore_backup");

/** 취소하면 null. */
export const savePicture = async (png: Blob) =>
  invoke<string | null>("save_picture", new Uint8Array(await png.arrayBuffer()));
