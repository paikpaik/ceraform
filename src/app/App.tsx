import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as api from "../bridge/commands";
import type { Basis, Brush, Coat, DocumentView, Generator, MoldKind, Part, Place, Point, SceneObject, TemplateFormat, TemplateOptions, Vec3 } from "../bridge/model";
import { Icon } from "../components/Icon";
import { Pointed, Section } from "../components/Section";
import { TextField } from "../components/TextField";
import { ChatDock } from "../features/chat/ChatDock";
import { useChat } from "../features/chat/useChat";
import { CoilEditor } from "../features/coil/CoilEditor";
import { carved, feetFor, feetName, grounded, takesFeet } from "../features/feet/feet";
import { FreeformEditor } from "../features/freeform/FreeformEditor";
import { gripIn, isMirrored, moved, reshaped, type Grip, type Mirror, type Span } from "../features/freeform/freeform";
import { FiringPanel } from "../features/glaze/FiringPanel";
import { GlazePanel } from "../features/glaze/GlazePanel";
import type { ExampleId } from "../features/guide/examples";
import { GuideDock } from "../features/guide/GuideDock";
import { targetFor, type Go } from "../features/guide/places";
import { ClayPanel } from "../features/inspector/ClayPanel";
import { JoinPanel } from "../features/inspector/JoinPanel";
import { Measurements } from "../features/inspector/Measurements";
import { PartList } from "../features/inspector/PartList";
import { openGroup, partAt, withPart, type PartPath } from "../features/inspector/parts";
import { DEFAULT_DRILL, PiercePanel, type Drill } from "../features/inspector/PiercePanel";
import { PlacementFields } from "../features/inspector/PlacementFields";
import { SectionPanel, TemplatePanel } from "../features/template/TemplatePanel";
import { ShapeFields } from "../features/inspector/ShapeFields";
import { MakingPanel, type MakingScene } from "../features/making/MakingPanel";
import { notYet } from "../features/making/steps";
import { subjectOf } from "../features/chat/next";
import { canMold, moldScene, rememberBed, rememberedBed, type MoldView } from "../features/mold/mold";
import { MoldDrawing } from "../features/mold/MoldDrawing";
import { MoldPanel } from "../features/mold/MoldPanel";
import { useMold } from "../features/mold/useMold";
import { ObjectPanel } from "../features/objects/ObjectPanel";
import { besideAll, carriesOn, createShape, hasUnevenWall, hostFor, iconOf, isWheel, LOST, takesLid } from "../features/objects/presets";
import { readPhoto, type LoadedPhoto } from "../features/photo/image";
import { PhotoImport } from "../features/photo/PhotoImport";
import { usePhotoDrop } from "../features/photo/usePhotoDrop";
import { ProfileEditor } from "../features/profile/ProfileEditor";
import { WheelEditor } from "../features/profile/WheelEditor";
import { DEFAULT_BRUSH, SculptPanel, SculptStart } from "../features/sculpt/SculptPanel";
import { checksShape, ShapeCheck } from "../features/sculpt/ShapeCheck";
import { SettingsDialog } from "../features/settings/SettingsDialog";
import { TouchPanel } from "../features/touch/TouchPanel";
import type { Now } from "../features/tutorial/lessons";
import { Tutorial } from "../features/tutorial/Tutorial";
import { TexturePanel } from "../features/texture/TexturePanel";
import { TrayEditor } from "../features/tray/TrayEditor";
import { Viewport, type ViewportHandle } from "../features/viewport/Viewport";
import { WorksheetDialog } from "../features/worksheet/WorksheetDialog";
import { Leftovers } from "./Leftovers";
import { Toast } from "./Toast";
import { Toolbar } from "./Toolbar";
import { useDocument } from "./useDocument";
import { Welcome } from "./Welcome";

export type Action = "new" | "open" | "save" | "saveAs" | "undo" | "redo";

const NO_OBJECTS: SceneObject[] = [];

/** 형태가 가장 잘 드러나는 배 언저리의 고리. */
const FIRST_GRIP: Grip = { ring: 2, point: null };

const PATH_KINDS = { sweep: "path", spout: "spout" } as const;

/** 가이드가 짚은 묶음을 도드라지게 두는 시간. */
const POINT_MS = 1600;

const isTyping = (target: EventTarget | null) =>
  target instanceof HTMLElement && target.closest("input, select, textarea") !== null;

export function App() {
  const { document: doc, error, setError, enqueue, accept, run, edit, endStroke, load } = useDocument();
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  // 합친 객체 안에서 고치고 있는 파트
  const [partPath, setPartPath] = useState<PartPath>([]);
  const [brush, setBrush] = useState<Brush>(DEFAULT_BRUSH);
  const [sculptOn, setSculptOn] = useState(false);
  const [drill, setDrill] = useState<Drill>(DEFAULT_DRILL);
  const [drillOn, setDrillOn] = useState(false);
  // 자유형 기물에서 고른 고리와 점
  const [grip, setGrip] = useState<Grip>(FIRST_GRIP);
  const [span, setSpan] = useState<Span>("point");
  // 끄는 동안 지킬 대칭. 기물이 그 방향으로 대칭일 때만 듣는다.
  const [mirrorWanted, setMirror] = useState<Mirror | null>(null);
  const [shaping, setShaping] = useState(true);
  const [preview, setPreview] = useState<({ id: string } & Partial<Pick<SceneObject, "generator" | "transform" | "coats" | "mold" | "textures" | "touch">>) | null>(null);
  const [worksheetOpen, setWorksheetOpen] = useState(false);
  /** 제작 가이드를 보고 있는 객체. */
  const [makingId, setMakingId] = useState<string | null>(null);
  const [makingScene, setMakingScene] = useState<MakingScene | null>(null);
  const [bedMm, setBedMm] = useState(rememberedBed);
  const [moldView, setMoldView] = useState<{ id: string; view: MoldView } | null>(null);
  const [colorPreview, setColorPreview] = useState<string | null>(null);
  const [shapeError, setShapeError] = useState<string | null>(null);
  const [template, setTemplate] = useState<TemplateOptions>({
    basis: "forming",
    seam: { type: "miter" },
    paper: "a4",
  });
  const [notice, setNotice] = useState<string | null>(null);
  const [leftovers, setLeftovers] = useState<api.Leftover[]>([]);
  const [photo, setPhoto] = useState<LoadedPhoto | null>(null);
  // 한 번도 열지 않았으면 null. 그때까지는 Claude Code를 찾지 않는다.
  const [chatOpen, setChatOpen] = useState<boolean | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  /** 설정에서 보관함을 고칠 때마다 는다. 패널이 목록을 다시 읽게 한다. */
  const [shelf, setShelf] = useState(0);
  const [guideOpen, setGuideOpen] = useState(false);
  /** 연 예제와, 그것으로 시작한 프로젝트. */
  const [tried, setTried] = useState<{ id: ExampleId; project: string } | null>(null);
  const [pointed, setPointed] = useState<string | null>(null);
  /** 따라 하기를 하고 있는 프로젝트. 다른 것을 열면 끝난다. */
  const [touring, setTouring] = useState<string | null>(null);
  const [turns, setTurns] = useState(0);
  const hearEdit = useRef<(text: string) => boolean>(() => false);
  const photoInput = useRef<HTMLInputElement>(null);
  const viewport = useRef<ViewportHandle>(null);

  // 보냈지만 아직 답을 받지 못한 객체. 다음 편집이 옛 값 위에 쌓여 앞선 편집을 지우지 않게, 문서보다 앞세운다.
  const [sent, setSent] = useState<Record<string, SceneObject>>({});
  const saved = doc?.project.objects ?? NO_OBJECTS;
  const objects = useMemo(() => saved.map((object) => sent[object.id] ?? object), [saved, sent]);
  // 고른 순서를 지킨다. 실행 취소로 사라진 객체는 빠진다.
  const chosen = selectedIds.flatMap((id) => objects.find((object) => object.id === id) ?? []);
  const selected = chosen.length === 1 ? chosen[0] : null;
  const part = selected && partAt(selected.generator, partPath);
  const opened = selected && openGroup(selected.generator, partPath);
  /** 열어 둔 묶음에서 고른 파트. 묶음 전체를 보고 있으면 null. */
  const activePart = opened && part && partPath.length > opened.path.length ? partPath[opened.path.length] : null;
  const sculpted = selected?.generator.type === "sculpted" ? selected.generator : null;
  const sculptId = sculpted && sculptOn && !drillOn ? selected!.id : null;
  const sculpt = useMemo(() => (sculptId ? { id: sculptId, brush } : null), [sculptId, brush]);
  const drillId = drillOn && selected ? selected.id : null;
  const pierce = useMemo(() => (drillId ? { id: drillId, radiusMm: drill.diameterMm / 2 } : null), [drillId, drill]);
  /** 속성 패널과 도면 편집기가 다루는 대상. */
  const target: Part | null = part ?? selected;
  const drafted = useMemo(
    () =>
      preview ? objects.map((o) => (o.id === preview.id ? { ...o, ...preview } : o)) : objects,
    [objects, preview],
  );
  const molded = drafted.find((o) => o.id === selected?.id) ?? null;
  const clayNow = doc?.project.clay ?? null;
  const moldResult = useMold(molded?.id ?? null, molded?.generator ?? null, molded?.mold ?? null, clayNow, bedMm);
  const moldNow = moldResult.report;
  const viewing = moldNow && molded?.mold && moldView?.id === molded.id ? moldView.view : null;
  const guided = selected !== null && makingId === selected.id;
  /** 문서의 기물 대신 몰드나 제작 단계를 보고 있다. 이때는 고르거나 옮길 수 없다. */
  const apart = viewing !== null || guided;
  const stage = guided ? makingScene : null;
  const tour = useMemo<Now>(() => ({ objects, selectedIds, turns, guided }), [objects, selectedIds, turns, guided]);
  const shown = useMemo(() => {
    if (stage) return stage.shown;
    if (viewing) return moldScene(molded!, molded!.mold!, moldNow!, clayNow!, viewing, bedMm);
    // 빚는 것은 문양과 손맛을 얹기 전의 흙이다.
    return drafted.map((o) => (o.id === sculptId && (o.textures.length || o.touch) ? { ...o, textures: [], touch: null } : o));
  }, [stage, viewing, molded, moldNow, clayNow, drafted, bedMm, sculptId]);

  const act = useCallback(
    async (action: Action) => {
      // 입력 중이던 값을 먼저 확정한다. 확정된 편집은 아래 요청보다 앞에 줄을 선다.
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      setNotice(null);
      switch (action) {
        case "new":
        case "open":
          if (await load(action === "new" ? api.newProject : api.openProject)) setSelectedIds([]);
          break;
        case "save":
        case "saveAs":
          await load(() => api.saveProject(action === "saveAs"));
          break;
        case "undo":
          await load(api.undo);
          break;
        case "redo":
          await load(api.redo);
          break;
      }
    },
    [load],
  );

  // 가이드와 대화는 같은 자리를 쓴다.
  const showChat = (open: boolean) => {
    setChatOpen((old) => (open ? true : old === null ? null : false));
    if (open) setGuideOpen(false);
  };
  const showGuide = useCallback((open: boolean) => {
    setGuideOpen(open);
    if (open) setChatOpen((old) => (old === null ? null : false));
  }, []);

  useEffect(() => {
    if (pointed === null) return;
    const timer = setTimeout(() => setPointed(null), POINT_MS);
    return () => clearTimeout(timer);
  }, [pointed]);

  const beginTour = useRef<() => void>(() => {});
  useEffect(() => {
    const unlisten = listen<Action | "guide" | "settings" | "tutorial">("menu", ({ payload }) => {
      if (payload === "tutorial") return beginTour.current();
      if (payload === "guide") return showGuide(true);
      if (payload === "settings") return setSettingsOpen(true);
      const writing = document.activeElement;
      // 대화에 쓰던 글이 있으면 기물 대신 글을 되돌린다.
      if ((payload === "undo" || payload === "redo") && writing instanceof HTMLTextAreaElement && writing.value) document.execCommand(payload);
      else void act(payload);
    });
    return () => void unlisten.then((stop) => stop());
  }, [act, showGuide]);

  useEffect(() => {
    const stops = [
      listen<DocumentView>("document-opened", ({ payload }) => {
        void load(async () => payload);
        setSelectedIds([]);
      }),
      listen<string>("autosave-failed", ({ payload }) => setError(`자동 저장을 하지 못했습니다. ${payload}`)),
    ];
    return () => stops.forEach((stop) => void stop.then((end) => end()));
  }, [load, setError]);

  useEffect(() => {
    void api.listLeftovers().then(setLeftovers, (reason) => setError(String(reason)));
  }, [setError]);
  const dropLeftover = (id: string) => setLeftovers((old) => old.filter((one) => one.id !== id));
  const recover = async (id: string) => {
    if (!(await load(() => api.recoverLeftover(id)))) return;
    setSelectedIds([]);
    setLeftovers([]);
    setNotice("남아 있던 작업을 되살렸습니다. 저장하면 파일에 반영됩니다");
  };

  const changeBed = (value: number) => {
    rememberBed(value);
    setBedMm(value);
  };

  const turn = useChat(
    {
      selectedIds,
      enqueue,
      accept,
      select: (id) => choose(id, false),
      capture: (wanted, angle, id, stage) => {
        closeMaking();
        if (stage) choose(stage.id, false);
        setMoldView(stage ?? null);
        return viewport.current!.capture(wanted, angle, id);
      },
      showMold: (id) => {
        choose(id, false);
        setMoldView((old) => (old?.id === id ? old : { id, view: "open" }));
      },
      bedMm,
      setBed: changeBed,
    },
    (text) => {
      // 대화가 보이면 거기에 적히므로 따로 알리지 않는다.
      if (!(hearEdit.current(text) && chatOpen)) setNotice(`Claude: ${text}`);
    },
  );

  const replace = async (next: SceneObject) => {
    const before = objects.find((o) => o.id === next.id);
    const object = before ? grounded(before, next) : next;
    setSent((old) => ({ ...old, [object.id]: object }));
    setPreview(null);
    await edit({ type: "replaceObject", object });
    // 거부되면 문서에 남은 마지막 정상 모델로 돌아간다.
    setSent((old) => {
      if (old[object.id] !== object) return old;
      const { [object.id]: _, ...rest } = old;
      return rest;
    });
  };
  /** 여러 개를 옮겨도 실행 취소 한 번으로 돌아온다. */
  const place = async (places: Place[]) => {
    const moved = places.flatMap(({ id, transform }) => {
      const object = objects.find((o) => o.id === id);
      return object ? [{ ...object, transform }] : [];
    });
    setSent((old) => ({ ...old, ...Object.fromEntries(moved.map((object) => [object.id, object])) }));
    setPreview(null);
    await edit({ type: "placeObjects", places: moved.map(({ id, transform }) => ({ id, transform })) });
    setSent((old) => Object.fromEntries(Object.entries(old).filter(([, object]) => !moved.includes(object))));
  };
  const select = async (request: Promise<string | null | undefined>) => {
    const id = await request;
    if (id) choose(id, false);
  };
  const choose = (id: string | null, additive: boolean) => {
    setPartPath([]);
    if (additive || id !== makingId) closeMaking();
    if (additive || id !== selected?.id) setGrip(FIRST_GRIP);
    if (additive || id !== selected?.id) setDrillOn(false);
    if (!additive) setSelectedIds(id ? [id] : []);
    else if (id) setSelectedIds((ids) => (ids.includes(id) ? ids.filter((old) => old !== id) : [...ids, id]));
  };
  /** 합친 객체의 파트를 고치면 그 파트만 바꾼 전체 형상을 만든다. */
  const shapeWith = (next: Partial<Part>): Generator | null =>
    selected && part
      ? withPart(selected.generator, partPath, { ...part, ...next })
      : (next.generator ?? null);
  const commit = (next: Partial<Part>) => {
    if (!selected || !target) return;
    const [old, now] = [target.generator, next.generator];
    // 이름을 따로 짓지 않았으면 종류를 따라 바뀐다.
    if (old.type === "feet" && now?.type === "feet" && target.name === feetName(old.form)) {
      next = { ...next, name: feetName(now.form) };
    }
    void replace(part ? { ...selected, generator: shapeWith(next)! } : { ...selected, ...next });
  };
  const prepareSculpt = async (id: string, detailMm: number) => {
    if ((await edit({ type: "prepareSculpt", id, detailMm })) !== undefined) {
      setDrillOn(false);
      setSculptOn(true);
    }
  };
  const fitLid = (vessel: string, lid: string | null) => edit({ type: "fitLid", vessel, lid });
  const addFeet = async (vessel: SceneObject) => {
    const feet = feetFor("ring", vessel.generator);
    const part: Part = {
      name: feetName(feet.form),
      transform: { position: [0, 0, 0], rotationQuaternion: [0, 0, 0, 1] },
      generator: feet,
    };
    if ((await edit({ type: "addPart", id: vessel.id, part })) === undefined) return;
    // 종류와 치수를 바로 고를 수 있게 연다.
    const { generator } = vessel;
    setPartPath([generator.type === "boolean" && generator.operation === "union" ? generator.parts.length : 1]);
  };
  /** 고른 기물을 점으로 옮긴다. 크기와 두께, 붙인 파트는 그대로다. */
  const carryOn = async (generator: Generator) => {
    const made = await run(() => api.intoFreeform(generator));
    if (!made) return;
    setGrip(FIRST_GRIP);
    setShaping(true);
    commit({ generator: made });
  };
  const attach = (host: string, id: string) =>
    void select(edit({ type: "joinObjects", ids: [host, id], operation: "union" }));
  const drillAt = (id: string, point: Vec3, normal: Vec3) => {
    setPartPath([]);
    void edit({ type: "pierceObject", id, point, normal, ...drill });
  };
  const add = (kind: Parameters<typeof createShape>[0]) =>
    void select(edit({ type: "addObject", ...createShape(kind, objects, selected) }));
  const goTo = (go: Go, among = objects, picked = selected) => {
    if (go.to === "add") return add(go.kind);
    if (go.to === "photo") return photoInput.current?.click();
    if (go.to === "chat") return showChat(true);
    const target = targetFor(go, among, picked);
    if (target === undefined) return;
    if (go.to === "attach") return void select(edit({ type: "addObject", ...createShape(go.kind, among, target) }));
    closeMaking();
    setSculptOn(false);
    setDrillOn(false);
    if (target) choose(target.id, false);
    if (target && go.title !== "석고 몰드") setMoldView(null);
    setPointed(go.title);
  };
  const openExample = async (id: ExampleId, then?: Go) => {
    setNotice(null);
    // 처음 여는 예제는 형상을 검사하느라 몇 초 걸리기도 한다.
    const slow = setTimeout(() => setNotice("예제를 여는 중입니다…"), 250);
    let next: DocumentView | null = null;
    const opened = await load(async () => (next = await api.openExample(id)));
    clearTimeout(slow);
    setNotice(null);
    if (!opened) return;
    const { projectId, objects: made } = next!.project;
    choose(made[0].id, false);
    setMoldView(made[0].mold && { id: made[0].id, view: "open" });
    setTried({ id, project: projectId });
    showGuide(true);
    if (then) goTo(then, made, made[0]);
  };
  const startTutorial = async () => {
    setNotice(null);
    let project = doc?.project.projectId;
    if (objects.length > 0) {
      // 하던 작업은 저장할지 묻고 비운다. 취소하면 그대로 둔다.
      let next: DocumentView | null = null;
      if (!(await load(async () => (next = await api.newProject())))) return;
      project = next!.project.projectId;
    }
    choose(null, false);
    setMoldView(null);
    setSculptOn(false);
    showGuide(false);
    showChat(false);
    setTouring(project ?? null);
  };
  beginTour.current = () => void startTutorial();
  const importPhoto = async (file: File) => {
    setNotice(null);
    try {
      const next = await readPhoto(file);
      setError(null);
      closePhoto();
      setPhoto(next);
    } catch (reason) {
      setError((reason as Error).message);
    }
  };
  const closePhoto = () =>
    setPhoto((old) => {
      if (old) URL.revokeObjectURL(old.url);
      return null;
    });
  const dropping = usePhotoDrop((file) => void importPhoto(file));
  const remove = useCallback((id: string) => void edit({ type: "deleteObject", id }), [edit]);

  const removeSelected = useRef<() => void>(() => {});
  removeSelected.current = () => selected && remove(selected.id);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.key === "Delete" || event.key === "Backspace") && !isTyping(event.target)) {
        removeSelected.current();
      }
      if ((event.key === "[" || event.key === "]") && !isTyping(event.target)) {
        const k = event.key === "]" ? 1.15 : 1 / 1.15;
        setBrush((b) => ({ ...b, radiusMm: Math.round(Math.min(500, Math.max(0.5, b.radiusMm * k)) * 10) / 10 }));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const exportModel = async (scope: "selected" | "all", basis: Basis, format: api.ModelFormat) => {
    setNotice(null);
    const targets = scope === "all" ? objects : chosen;
    const files = await run(() => api.exportModel(targets.map((o) => o.id), basis, format));
    if (files?.length) {
      const label = basis === "finished" ? "완성" : "성형";
      setNotice(`${format.toUpperCase()} ${files.length}개를 저장했습니다 (단위 mm, ${label} 크기)`);
    }
  };

  const exportMold = async (id: string, kind: MoldKind, format: api.ModelFormat) => {
    setNotice(null);
    const files = await run(() => api.exportMold(id, kind === "form" ? { kind, bedMm } : { kind }, format));
    if (files?.length) setNotice(`${kind === "form" ? "거푸집 조각" : "몰드 파트"} ${files.length}개를 저장했습니다 (단위 mm, 실제 크기)`);
  };

  const savePicture = async (background: string | null) => {
    setNotice(null);
    const saved = await run(async () => api.savePicture(await viewport.current!.picture(background)));
    if (saved) setNotice("그림을 저장했습니다");
  };

  const closeMaking = () => {
    setMakingId(null);
    setMakingScene(null);
  };
  const openMaking = () => {
    // 대화에서 부르면 하나뿐인 기물을 고르지 않은 채일 수 있다.
    const object = subjectOf(objects, selectedIds);
    if (!object) return;
    const why = notYet(object);
    if (why) return setNotice(why);
    choose(object.id, false);
    setMoldView(null);
    setSculptOn(false);
    setDrillOn(false);
    setPreview(null);
    setNotice(null);
    // 사용 가이드까지 펴 두면 기물이 너무 작아진다. 대화는 물어보며 만들 수 있게 둔다.
    showGuide(false);
    setMakingId(object.id);
  };

  const openWorksheet = () => {
    closeMaking();
    // 몰드나 빚던 흙이 아니라 다 만든 기물을 그린다.
    setMoldView(null);
    setSculptOn(false);
    setNotice(null);
    setWorksheetOpen(true);
  };

  const exportTemplate = async (id: string, format: TemplateFormat) => {
    setNotice(null);
    if (await run(() => api.exportTemplate(id, format, template))) {
      setNotice("재단 템플릿을 저장했습니다. 인쇄할 때 배율을 100%(실제 크기)로 맞춰 주세요");
    }
  };

  const exportSection = async (id: string, format: TemplateFormat) => {
    setNotice(null);
    if (await run(() => api.exportSection(id, format, template))) setNotice("단면 도안을 저장했습니다");
  };

  if (!doc) return <p role="alert">{error}</p>;

  const { clay, firing } = doc.project;
  const kiln = { clay: colorPreview === null ? clay : { ...clay, firedColor: colorPreview }, firing };
  const generator = target?.generator;
  const host = selected && hostFor(selected, objects);
  const profile =
    generator?.type === "extrusion"
      ? { kind: "outline" as const, points: generator.outline, with: (outline: Point[]) => ({ ...generator, outline }) }
      : generator?.type === "sweep" || generator?.type === "spout"
        ? { kind: PATH_KINDS[generator.type], points: generator.path, with: (path: Point[]) => ({ ...generator, path }) }
        : null;
  const previewShape = (next: Generator | null) => {
    const shape = next && shapeWith({ generator: next });
    if (!shape || !selected) return setPreview(null);
    const { transform } = grounded(selected, { ...selected, generator: shape });
    setPreview({ id: selected.id, generator: shape, transform });
  };
  const previewing = preview && preview.id === selected?.id ? (preview.generator ?? null) : null;
  const previewed = previewing && part ? partAt(previewing, partPath)?.generator : previewing;
  const message = error ?? shapeError;
  const freeform = !apart && selected && generator?.type === "freeform" ? generator : null;
  const shownForm = previewed?.type === "freeform" ? previewed : freeform;
  const mirror = freeform && mirrorWanted !== null && isMirrored(freeform, mirrorWanted) ? mirrorWanted : null;
  const cage = !freeform || !shownForm || pierce ? null : {
    id: selected!.id,
    within: partPath.map((_, i) => partAt(selected!.generator, partPath.slice(0, i + 1))!.transform),
    rings: shownForm.rings,
    edges: shownForm.edges,
    grip: gripIn(shownForm.rings, grip),
    span,
    touch: molded?.touch ? { generator: previewing ?? selected!.generator, touch: molded.touch } : null,
  };

  return (
    <div className={chatOpen || guideOpen ? "layout talking" : "layout"}>
      <Toolbar
        document={doc}
        selectedCount={chosen.length}
        onAction={(action) => void act(action)}
        chatOpen={chatOpen === true}
        onChat={() => showChat(!chatOpen)}
        guideOpen={guideOpen}
        onGuide={() => showGuide(!guideOpen)}
        onSettings={() => setSettingsOpen(true)}
        onRename={(name) => void edit({ type: "renameProject", name })}
        onExport={(scope, basis, format) => void exportModel(scope, basis, format)}
        onPicture={(background) => void savePicture(background)}
        onWorksheet={openWorksheet}
      />
      <ObjectPanel
        objects={objects}
        selectedIds={selectedIds}
        onSelect={choose}
        onAdd={add}
        onPhoto={() => photoInput.current?.click()}
        onDuplicate={(id) => void select(edit({ type: "duplicateObject", id }))}
        onDelete={remove}
      />
      <main>
        <Viewport
          ref={viewport}
          objects={shown}
          stage={stage ? { key: stage.key, spread: false, room: stage.room } : viewing && { key: `${selected!.id}/${viewing}`, spread: viewing !== "closed" }}
          selectedIds={apart ? [] : selectedIds}
          kiln={kiln}
          onSelect={(id, additive) => {
            if (!apart) choose(id, additive);
          }}
          onPlace={(places) => void place(places)}
          sculpt={apart ? null : sculpt}
          pierce={apart ? null : pierce}
          onPierce={drillAt}
          onTurn={() => setTurns((n) => n + 1)}
          cage={cage}
          shaping={shaping}
          onShaping={setShaping}
          onGrip={setGrip}
          onReshape={(held, to, done) => {
            if (!freeform || !to) return previewShape(null);
            const next = reshaped(freeform, { rings: moved(freeform.rings, held, to, span) }, mirror, held.point ?? 0);
            if (done) commit({ generator: next });
            else previewShape(next);
          }}
          onStrokeEnd={endStroke}
          onError={setError}
          onShapeError={setShapeError}
        >
          {objects.length === 0 && touring !== doc.project.projectId && (
            <Welcome
              onTutorial={() => void startTutorial()}
              onAdd={add}
              onOpen={() => void act("open")}
              onPhoto={() => photoInput.current?.click()}
              onExample={(id) => void openExample(id)}
              onGuide={() => showGuide(true)}
            />
          )}
          {message ? (
            <Toast tone="alert" text={message} onClose={error ? () => setError(null) : undefined} />
          ) : (
            notice && <Toast tone="status" text={notice} onClose={() => setNotice(null)} />
          )}
        </Viewport>
        {viewing && <MoldDrawing section={moldNow!.section} />}
        {!apart && selected && generator?.type === "wheel" && (
          <WheelEditor
            key={`${selected.id}/${partPath}`}
            wheel={generator}
            shown={previewed?.type === "wheel" ? previewed : generator}
            onPreview={previewShape}
            onCommit={(next) => commit({ generator: next })}
          />
        )}
        {!apart && selected && generator?.type === "tray" && (
          <TrayEditor
            key={`${selected.id}/${partPath}`}
            tray={generator}
            shown={previewed?.type === "tray" ? previewed : generator}
            onPreview={previewShape}
            onCommit={(next) => commit({ generator: next })}
          />
        )}
        {!apart && selected && generator?.type === "coil" && (
          <CoilEditor
            key={`${selected.id}/${partPath}`}
            coil={generator}
            shown={previewed?.type === "coil" ? previewed : generator}
            onPreview={previewShape}
            onCommit={(next) => commit({ generator: next })}
          />
        )}
        {freeform && (
          <FreeformEditor
            key={`${selected!.id}/${partPath}`}
            shape={freeform}
            shown={shownForm!}
            grip={grip}
            span={span}
            mirror={mirror}
            onGrip={setGrip}
            onSpan={setSpan}
            onMirror={setMirror}
            onPreview={previewShape}
            onCommit={(next) => commit({ generator: next })}
          />
        )}
        {!apart && selected && profile && (
          <ProfileEditor
            key={`${selected.id}/${partPath}`}
            kind={profile.kind}
            points={profile.points}
            onPreview={(points) => previewShape(points && profile.with(points))}
            onCommit={(points) => commit({ generator: profile.with(points) })}
          />
        )}
      </main>
      {guided && (
        <MakingPanel
          key={selected.id}
          project={doc.project.projectId}
          object={selected}
          revision={doc.revision}
          clay={clay}
          firing={firing}
          seam={template.seam}
          onScene={setMakingScene}
          onClose={closeMaking}
        />
      )}
      <Pointed value={pointed}>
        <aside className="panel inspector" hidden={guided}>
          {chosen.length > 1 ? (
            <Section title={`객체 ${chosen.length}개`}>
              <JoinPanel
                objects={chosen}
                onJoin={(ids, operation) => void select(edit({ type: "joinObjects", ids, operation }))}
                onFitLid={(vessel, lid) => void fitLid(vessel, lid)}
              />
            </Section>
          ) : selected && target ? (
            <div key={`${selected.id}/${partPath}`}>
              <div className="subject">
                <Icon name={iconOf(target.generator)} size={22} />
                <TextField plain label="이름" value={target.name} onCommit={(name) => commit({ name })} />
                {part && <small>{selected.name}의 파트</small>}
              </div>
              {host && (
                <button className="wide primary" data-tour="attach" onClick={() => attach(host.id, selected.id)}>
                  <Icon name="link" size={16} />
                  {host.name}에 붙이기
                </button>
              )}
              {opened && (
                <Section title="파트">
                  <PartList
                    generator={opened.group}
                    active={activePart}
                    onSelect={(index) => setPartPath(index === null ? opened.path : [...opened.path, index])}
                    onChange={(next) =>
                      void replace({
                        ...selected,
                        generator: opened.path.length
                          ? withPart(selected.generator, opened.path, {
                              ...partAt(selected.generator, opened.path)!,
                              generator: next,
                            })
                          : next,
                      })
                    }
                    onRemove={() => {
                      setPartPath(opened.path);
                      void replace({ ...selected, generator: withPart(selected.generator, partPath, null) });
                    }}
                    onLeave={opened.path.length ? () => setPartPath(opened.path.slice(0, -1)) : undefined}
                    onSeparate={
                      opened.path.length
                        ? undefined
                        : () => void select(edit({ type: "separateObject", id: selected.id }))
                    }
                  />
                </Section>
              )}
              {sculpted && (
                <Section title="손으로 빚기">
                  <SculptPanel
                    active={sculptId !== null}
                    brush={brush}
                    onToggle={(on) => {
                      setSculptOn(on);
                      if (on) setDrillOn(false);
                    }}
                    onBrush={setBrush}
                    onRefine={(detailMm) => void prepareSculpt(selected.id, detailMm)}
                    onReset={() => void replace({ ...selected, generator: sculpted.source })}
                  />
                </Section>
              )}
              {target.generator.type !== "boolean" && target.generator.type !== "sculpted" && (
                <Section title="모양" summary="완성 크기">
                  <ShapeFields
                    generator={target.generator}
                    onPreview={previewShape}
                    onCommit={(next) => commit({ generator: next })}
                  />
                  {carriesOn(target.generator) && !selected.mold && (
                    <button className="wide carry" title={LOST[target.generator.type]} onClick={() => void carryOn(target.generator)}>
                      <Icon name="points" size={16} />
                      점을 끌어 이어 만들기
                    </button>
                  )}
                </Section>
              )}
              <Section title="제작 치수">
                <Measurements id={selected.id} revision={doc.revision} />
                <button className="wide" onClick={openWorksheet}>
                  <Icon name="export" size={16} />
                  작업 지시서 만들기
                </button>
                {notYet(selected) === null && (
                  <button className="wide" data-tour="making" onClick={openMaking}>
                    <Icon name="guide" size={16} />
                    제작 가이드 보기
                  </button>
                )}
                {checksShape(selected.generator) && (
                  <ShapeCheck
                    id={selected.id}
                    revision={doc.revision}
                    minWallMm={brush.minWallMm}
                    bent={selected.touch !== null}
                    uneven={selected.touch !== null || hasUnevenWall(selected.generator)}
                  />
                )}
              </Section>
              <Section title="더하기">
                {takesLid(selected.generator) && (
                  <button className="wide" onClick={() => void select(fitLid(selected.id, null))}>
                    <Icon name="lid" size={16} />
                    맞는 뚜껑 만들기
                  </button>
                )}
                {takesFeet(selected.generator) && (
                  <button className="wide" onClick={() => void addFeet(selected)}>
                    <Icon name="feet" size={16} />
                    굽이나 다리 붙이기
                  </button>
                )}
                {carved(selected.generator) && <p className="hint">깎은 굽을 끄면 굽이나 다리를 붙일 수 있습니다.</p>}
                <PiercePanel active={drillOn} drill={drill} onToggle={setDrillOn} onDrill={setDrill} />
                {!sculpted && <SculptStart onStart={(detailMm) => void prepareSculpt(selected.id, detailMm)} />}
              </Section>
              {(canMold(selected.generator) || selected.mold) && (
                <Section title="석고 몰드">
                  <MoldPanel
                    generator={selected.generator}
                    mold={selected.mold}
                    {...moldResult}
                    view={viewing}
                    bedMm={bedMm}
                    onBed={changeBed}
                    onView={(view) => setMoldView(view && { id: selected.id, view })}
                    onChange={(mold) => void replace({ ...selected, mold })}
                    onPreview={(mold) => setPreview(mold && { id: selected.id, mold })}
                    onExport={(kind, format) => void exportMold(selected.id, kind, format)}
                  />
                </Section>
              )}
              <TouchPanel
                generator={selected.generator}
                touch={selected.touch}
                hidden={sculptId !== null}
                molded={selected.mold !== null}
                onPreview={(touch) => setPreview(touch && { id: selected.id, touch })}
                onCommit={(touch) => void replace({ ...selected, touch })}
              />
              <TexturePanel
                key={`${selected.id}/문양`}
                generator={selected.generator}
                textures={selected.textures}
                hidden={sculptId !== null}
                molded={selected.mold !== null}
                onPreview={(textures) => setPreview(textures && { id: selected.id, textures })}
                onCommit={(textures) => void replace({ ...selected, textures })}
                onError={setError}
              />
              <GlazePanel
                key={`${selected.id}/${shelf}`}
                object={selected}
                kiln={kiln}
                onPreview={(coats) => setPreview(coats && { id: selected.id, coats })}
                onCommit={(coats: Coat[]) => void replace({ ...selected, coats })}
                onFiring={(firing) => void replace({ ...selected, firing })}
                onError={setError}
              />
              {/* 기준 파트는 합친 객체의 원점이고, 붙은 굽은 기물의 바닥을 따라간다. */}
              {!(part && (partPath[partPath.length - 1] === 0 || part.generator.type === "feet")) && (
                <Section title="배치">
                  <PlacementFields transform={target.transform} onCommit={(transform) => commit({ transform })} />
                  {!part && !viewing && (
                    <button className="wide" onClick={() => viewport.current!.center()}>
                      <Icon name="center" size={16} />
                      작업대 가운데로
                    </button>
                  )}
                </Section>
              )}
              {(isWheel(selected.generator) || (!opened && !sculpted)) && (
                <Section title="도안">
                  {isWheel(selected.generator) ? (
                    <SectionPanel
                      options={template}
                      onChange={setTemplate}
                      onExport={(format) => void exportSection(selected.id, format)}
                    />
                  ) : (
                    <TemplatePanel
                      id={selected.id}
                      revision={doc.revision}
                      generator={selected.generator}
                      options={template}
                      onChange={setTemplate}
                      onExport={(format) => void exportTemplate(selected.id, format)}
                    />
                  )}
                </Section>
              )}
            </div>
          ) : (
            <p className="hint">객체를 고르면 여기에서 치수를 바꿀 수 있습니다.</p>
          )}
          <ClayPanel
            key={`점토/${shelf}`}
            clay={clay}
            onChange={(clay) => void edit({ type: "setClay", clay }).then(() => setColorPreview(null))}
            onPreviewColor={setColorPreview}
            onError={setError}
          />
          <FiringPanel key={`소성/${shelf}`} firing={firing} onChange={(firing) => void edit({ type: "setFiring", firing })} onError={setError} />
        </aside>
      </Pointed>
      {chatOpen !== null && (
        <ChatDock
          open={chatOpen}
          project={doc.project.projectId}
          revision={doc.revision}
          objects={objects}
          selectedIds={selectedIds}
          minWallMm={brush.minWallMm}
          onWorksheet={openWorksheet}
          onMaking={openMaking}
          turn={turn}
          hear={hearEdit}
          onClose={() => showChat(false)}
        />
      )}
      {guideOpen && (
        <GuideDock
          objects={objects}
          selected={selected}
          trying={tried?.project === doc.project.projectId ? tried.id : null}
          onGo={goTo}
          onExample={(id, then) => void openExample(id, then)}
          onTutorial={() => void startTutorial()}
          onClose={() => showGuide(false)}
        />
      )}
      {touring === doc.project.projectId && (
        <Tutorial
          now={tour}
          onPoint={(section) => {
            // 방금 짚은 곳이라도 다시 그 자리로 간다.
            setPointed(null);
            requestAnimationFrame(() => setPointed(section));
          }}
          onFace={() => viewport.current!.look()}
          onSave={() => void act("save")}
          onChat={() => {
            setTouring(null);
            showChat(true);
          }}
          onClose={() => setTouring(null)}
        />
      )}
      <input
        ref={photoInput}
        type="file"
        accept="image/*"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = ""; // 같은 파일을 다시 고를 수 있게 한다.
          if (file) void importPhoto(file);
        }}
      />
      {settingsOpen && (
        <SettingsDialog
          clay={clay}
          firing={firing}
          onStart={() => void load(api.getDocument)}
          onShelf={() => setShelf((n) => n + 1)}
          onClose={() => setSettingsOpen(false)}
        />
      )}
      {worksheetOpen && (
        <WorksheetDialog
          objects={objects}
          chosen={chosen}
          project={doc.project.name}
          clay={clay}
          firing={firing}
          seam={template.seam}
          bedMm={bedMm}
          portrait={(object) => viewport.current!.portrait(object)}
          onSaved={() => {
            setWorksheetOpen(false);
            setNotice("작업 지시서를 저장했습니다");
          }}
          onClose={() => setWorksheetOpen(false)}
        />
      )}
      {photo && (
        <PhotoImport
          key={photo.url}
          photo={photo}
          onCancel={closePhoto}
          onCreate={(name, wheel) => {
            closePhoto();
            const transform = besideAll(wheel, objects);
            void select(edit({ type: "addObject", name: name.slice(0, 60) || "기물", transform, generator: wheel }));
          }}
        />
      )}
      {leftovers.length > 0 && (
        <Leftovers
          items={leftovers}
          onRecover={(id) => void recover(id)}
          onDelete={(id) => void run(() => api.deleteLeftover(id).then(() => dropLeftover(id)))}
          onLater={() => setLeftovers([])}
        />
      )}
      {dropping && (
        <div className="drop-hint">
          <p>
            <Icon name="photo" size={32} />
            옆모습 사진을 놓으면 단면을 만듭니다
          </p>
        </div>
      )}
    </div>
  );
}
