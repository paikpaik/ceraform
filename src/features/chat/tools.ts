import * as api from "../../bridge/commands";
import type { Coat, DocumentView, Edit, Generator, Point, Project, SceneObject, Touch, Wheel, WheelMeasure } from "../../bridge/model";
import { DEFAULT_LAYER, type Kiln } from "../glaze/glazes";
import { firingText } from "../glaze/firing";
import { coatReport, coatsFrom, firingFrom, firingReport, glazeFrom, glazeReport, layerFrom, type Shelf } from "./coats";
import { hasCoils, shaken, startTouch, takesTouch, touchText } from "../touch/touch";
import { textureReport, texturesFrom } from "./textures";
import { textureName } from "../texture/texture";
import { bedFrom, moldFrom, moldSummary, viewFrom } from "./molds";
import { canMold, moldScene, type MoldView } from "../mold/mold";
import type { Shown, ViewAngle } from "../viewport/scene";
import { changesBetween, freshObjects, Ledger } from "./ledger";
import { FEET_KINDS, feetFor, feetName, grounded } from "../feet/feet";
import { withPart } from "../inspector/parts";
import { besideAll, createShape, hasUnevenWall, isVessel } from "../objects/presets";
import {
  changed,
  degreesOf,
  describe,
  findObject,
  findTarget,
  foundationOf,
  numberArg,
  overlay,
  quaternionOf,
  recordArg,
  surfaceAt,
  textArg,
  tidy,
  vectorArg,
  wheelSize,
  type Args,
  type PierceSpot,
} from "./shapes";

/** 도구가 앱을 다루는 길. 화면의 버튼과 같은 요청을 쓴다. */
export interface Studio {
  selectedIds: string[];
  /** Claude가 알고 있는 모습. */
  ledger: Ledger;
  /** 사용자가 끌거나 빚고 있으면 손을 뗄 때까지 기다린다. */
  idle(): Promise<void>;
  /** 앞선 요청이 끝난 뒤의 문서로 처리한다. */
  enqueue<T>(task: (current: DocumentView | null) => Promise<T>): Promise<T>;
  accept(next: DocumentView | null): boolean;
  select(id: string): void;
  /** `stage`를 주면 그 객체 대신 몰드를 보이는 화면을 담는다. */
  capture(objects: Shown[], angle: ViewAngle, id: string | null, stage?: { id: string; view: MoldView }): Promise<string>;
  /** 객체를 골라 몰드를 보인다. 이미 보고 있으면 보던 대로 둔다. */
  showMold(id: string): void;
  /** 프린터가 한 번에 뽑을 수 있는 가로세로. */
  bedMm: number;
  setBed(bedMm: number): void;
}

export interface Outcome {
  /** 대화에 돌려줄 내용. */
  report: unknown;
  /** JPEG data URL. */
  picture?: string;
  /** 문서를 바꿨을 때 화면에 띄울 말. */
  notice?: string;
}

type Tool = (args: Args, studio: Studio) => Promise<Outcome>;

const KINDS = {
  cup: "wheelCup",
  bowl: "wheelBowl",
  plate: "wheelPlate",
  vase: "wheelVase",
  tray: "tray",
  slab: "extrusion",
  box: "box",
  cylinder: "cylinder",
  coil: "coil",
  pinch: "bowl",
  freeform: "freeform",
  handle: "sweep",
  spout: "spout",
} as const;
const ADDED = [...Object.keys(KINDS), "feet"];

const MEASURES: [string, WheelMeasure, string][] = [
  ["heightMm", "height", "높이"],
  ["rimMm", "rim", "입구"],
  ["bellyMm", "belly", "몸통"],
  ["baseMm", "base", "바닥"],
];
const ANGLES: ViewAngle[] = ["studio", "front", "side", "top", "bottom"];

const read = <T>(studio: Studio, task: (doc: DocumentView) => Promise<T>) =>
  studio.enqueue(async (current) => {
    if (!current) throw new Error("프로젝트가 아직 열리지 않았습니다");
    return task(current);
  });

/** 최신 문서를 보고 정한 편집을 적용한다. 정하고 적용하는 사이에 다른 편집이 끼어들지 않는다. */
const change = async <T extends { edit: Edit }>(studio: Studio, plan: (doc: DocumentView) => Promise<T>) => {
  // 줄을 서기 전에 기다려야 사용자의 편집이 먼저 반영된다.
  await studio.idle();
  return read(studio, async (doc) => {
    const planned = await plan(doc);
    await refuseStale(doc, planned.edit, studio);
    const { document, createdId } = await api.applyCommand(doc.revision, planned.edit);
    studio.ledger.wrote(doc, document);
    studio.accept(document);
    return { ...planned, document, createdId };
  });
};

/** 사용자가 그사이 직접 바꾼 것을 모르고 고치려 하면, 지금 모습을 알려 주고 한 번 거절한다. */
async function refuseStale(doc: DocumentView, edit: Edit, studio: Studio) {
  const { ledger } = studio;
  if (ledger.strayed(doc)) throw new Error("사용자가 다른 프로젝트를 열었습니다. 더 고치지 말고 멈추세요");
  const { ids, clay, firing } = ledger.stale(doc, edit);
  if (!ids.length && !clay && !firing) return;
  const known = ledger.before(doc)!;
  const changes = await changesBetween(known, doc.project);
  const now = await situation(doc, known);
  ledger.learn(doc);
  throw new Error(
    `적용하지 않았습니다. 그사이 사용자가 직접 바꾼 것이 있습니다: ${changes.join("; ")}. 사용자가 바꾼 값은 지키고, 부탁받은 것만 지금 모습에 맞춰 다시 해 주세요. 지금 모습: ${JSON.stringify(now)}`,
  );
}

/** Claude가 모르는 것만 추린 지금 모습. */
const situation = async (doc: DocumentView, known: Project | null) =>
  tidy({
    ...((!known || JSON.stringify(known.clay) !== JSON.stringify(doc.project.clay)) && { clay: doc.project.clay }),
    ...((!known || JSON.stringify(known.firing) !== JSON.stringify(doc.project.firing)) && { firing: firingReport(doc.project.firing) }),
    objects: await Promise.all(freshObjects(known, doc.project).map((object) => summary(object, doc))),
  });

const nameOf = (doc: DocumentView, id: string | null) => doc.project.objects.find((o) => o.id === id)?.name ?? "";

const kilnOf = ({ project }: DocumentView, object?: SceneObject): Kiln => ({
  clay: project.clay,
  firing: object?.firing ?? project.firing,
});
const shelf = async (): Promise<Shelf> => {
  const [glazes, materials] = await Promise.all([api.listGlazes(), api.listMaterials()]);
  return { glazes, materials };
};

const summary = async (object: SceneObject, doc: DocumentView) =>
  tidy({
    id: object.id,
    name: object.name,
    position: object.transform.position,
    rotationDeg: degreesOf(object.transform),
    shape: await describe(object.generator),
    ...(object.coats.length && { glaze: object.coats.map((coat) => coatReport(coat, kilnOf(doc, object))) }),
    ...(object.firing && { ownFiring: firingReport(object.firing) }),
    ...(object.mold && { mold: object.mold }),
    ...(object.textures.length && { textures: object.textures.map(textureReport) }),
    ...(object.touch && { touch: object.touch }),
  });

/** 크게 바뀌는 치수를 하나씩 맞추면 옆선이 불룩해지므로, 먼저 전체를 비율대로 늘이거나 줄인다. */
async function scaled(wheel: Wheel, sizes: Args): Promise<Wheel> {
  const now = await wheelSize(wheel);
  const ratio = (key: keyof typeof now) => {
    const value = numberArg(sizes, key);
    return value === undefined || now[key] === null ? undefined : value / now[key];
  };
  const across = ratio("rimMm") ?? ratio("bellyMm") ?? ratio("baseMm") ?? 1;
  const up = ratio("heightMm") ?? 1;
  if (!(across > 0 && up > 0)) throw new Error("치수는 0보다 커야 합니다");
  const scale = (points: Point[]) => points.map(([r, y]): Point => [r * across, y * up]);
  const { foot } = wheel;
  return {
    ...wheel,
    outer: scale(wheel.outer),
    inner: wheel.inner && scale(wheel.inner),
    foot: foot && { ...foot, diameterMm: foot.diameterMm * across },
  };
}

/** 새 기물이면 주지 않은 치수도 비율대로 따라 바뀐다. */
async function resized(generator: Generator, sizes: Args, fresh = false): Promise<Generator> {
  if (generator.type === "wheel" && Object.keys(sizes).length) {
    const reshaped = numberArg(sizes, "rimMm") !== undefined && numberArg(sizes, "baseMm") !== undefined;
    if (fresh || (reshaped && (await wheelSize(generator)).bellyMm === null)) generator = await scaled(generator, sizes);
  }
  for (const [key, measure] of MEASURES) {
    const value = numberArg(sizes, key);
    if (value === undefined) continue;
    if (generator.type !== "wheel") throw new Error("물레 기물이 아닙니다. change_shape로 값을 바꿔 주세요");
    generator = await api.fitWheel(generator, measure, value);
  }
  return generator;
}

/** 굽과 다리는 기물의 바닥에 맞춰 만들어지므로 자리를 따로 잡지 않고 바로 붙인다. */
const addFeet: Tool = async (args, studio) => {
  if (vectorArg(args, "position")) throw new Error("굽과 다리는 기물의 바닥을 따라갑니다. 자리는 shape의 insetMm과 turnDeg로 정하세요");
  const patch = recordArg(args, "shape") ?? {};
  const { host, name, document } = await change(studio, async (doc) => {
    const host = findObject(doc, textArg(args, "attachTo"), studio.selectedIds);
    const form = recordArg(patch, "form") ?? {};
    const kind = form.shape ?? (form.type === "legs" ? "round" : "ring");
    const known = FEET_KINDS.find(({ value }) => value === kind);
    if (!known) throw new Error(`form.shape는 ${FEET_KINDS.map((k) => k.value).filter((k) => k !== "ring").join(", ")} 가운데 하나입니다`);
    const generator = overlay(feetFor(known.value, host.generator), patch);
    const name = textArg(args, "name") ?? (generator.type === "feet" ? feetName(generator.form) : "굽");
    const transform = { position: [0, 0, 0], rotationQuaternion: [0, 0, 0, 1] } as SceneObject["transform"];
    return { host, name, edit: { type: "addPart", id: host.id, part: { name, transform, generator } } as Edit };
  });
  studio.select(host.id);
  const object = document.project.objects.find((o) => o.id === host.id)!;
  return { report: { added: await summary(object, document) }, notice: `${host.name}에 ${name} 붙이기` };
};

const TOOLS: Record<string, Tool> = {
  get_project: (_, studio) =>
    read(studio, async (doc) => {
      const { project, path, dirty } = doc;
      studio.ledger.learn(doc);
      return {
      report: {
        name: project.name,
        file: path === null ? "아직 저장한 적 없음" : dirty ? "저장 안 된 변경 있음" : "저장됨",
        clay: tidy({
          name: project.clay.name,
          dryingPercent: project.clay.dryingRate * 100,
          firingPercent: project.clay.firingRate * 100,
          densityGPerCm3: project.clay.densityGPerCm3,
          firedColor: project.clay.firedColor,
          expansion: project.clay.expansion,
          note: project.clay.source === "example" ? "예시 값" : "직접 잰 값",
        }),
        selected: project.objects.filter((o) => studio.selectedIds.includes(o.id)).map((o) => o.name),
        firing: firingReport(project.firing),
        objects: await Promise.all(project.objects.map((object) => summary(object, doc))),
      },
    };
    }),

  measure_object: (args, studio) =>
    read(studio, async (doc) => {
      const object = findObject(doc, textArg(args, "object"), studio.selectedIds);
      const [inspection, wall] = await Promise.all([
        api.inspectObject(object.id),
        hasUnevenWall(object.generator) || isVessel(object.generator) ? api.checkShape(object.id) : null,
      ]);
      const { mold } = object;
      const molded = mold && {
        mold: await api.moldReport(object.generator, mold, doc.project.clay, studio.bedMm).then(
          (report) => moldSummary(mold, report, studio.bedMm),
          (reason) => ({ settings: mold, problem: String(reason) }),
        ),
      };
      return { report: tidy({ name: object.name, ...inspection, ...(wall && { wall }), ...molded }) };
    }),

  look: (args, studio) =>
    read(studio, async (doc) => {
      const angle = (textArg(args, "angle") ?? "studio") as ViewAngle;
      if (!ANGLES.includes(angle)) throw new Error(`angle은 ${ANGLES.join(", ")} 가운데 하나입니다`);
      const wanted = textArg(args, "object");
      const { objects, clay } = doc.project;
      const view = viewFrom(args);
      if (view) {
        const object = findObject(doc, wanted, studio.selectedIds);
        if (!object.mold) throw new Error(`'${object.name}'에는 몰드가 없습니다. set_mold로 만들어 주세요`);
        const { bedMm } = studio;
        const report = await api.moldReport(object.generator, object.mold, clay, bedMm);
        const pieces = moldScene(object, object.mold, report, clay, view, bedMm);
        return {
          report: `${object.name}의 몰드 ${view}, ${angle}`,
          picture: await studio.capture(pieces, angle, null, { id: object.id, view }),
        };
      }
      if (!objects.length) return { report: "아직 만든 것이 없습니다" };
      const object = wanted === undefined ? null : findObject(doc, wanted, []);
      return {
        report: `${object?.name ?? "전체"}, ${angle}`,
        picture: await studio.capture(objects, angle, object?.id ?? null),
      };
    }),

  async add_shape(args, studio) {
    const kind = textArg(args, "kind") as keyof typeof KINDS | "feet" | undefined;
    if (!kind || !ADDED.includes(kind)) throw new Error(`kind는 ${ADDED.join(", ")} 가운데 하나입니다`);
    if (kind === "feet") return addFeet(args, studio);
    const added = await change(studio, async (doc) => {
      const { objects } = doc.project;
      const attachTo = textArg(args, "attachTo");
      const fitted = kind === "handle" || kind === "spout";
      if (attachTo !== undefined && !fitted) throw new Error("attachTo는 손잡이와 물대에만 씁니다. 다른 파트는 놓은 뒤 join_objects로 합치세요");
      const host = attachTo === undefined ? null : findObject(doc, attachTo, []);
      // 손잡이만 만들어지고 붙이지 못하는 일이 없게 먼저 본다.
      if (host) await refuseStale(doc, { type: "duplicateObject", id: host.id }, studio);
      if (host && !isVessel(host.generator)) throw new Error(`'${host.name}'에는 붙일 수 없습니다. 속이 빈 기물을 골라 주세요`);
      const draft = createShape(KINDS[kind], objects, host);
      const generator = await resized(overlay(draft.generator, recordArg(args, "shape") ?? {}), recordArg(args, "size") ?? {}, true);
      const position = vectorArg(args, "position");
      const transform = fitted ? draft.transform : besideAll(generator, objects);
      const edit: Edit = {
        type: "addObject",
        name: textArg(args, "name") ?? draft.name,
        transform: position ? { ...transform, position } : transform,
        generator,
      };
      return { edit, host };
    });
    const { host, createdId, document } = added;
    const name = nameOf(document, createdId);
    if (!host) {
      studio.select(createdId!);
      const object = document.project.objects.find((o) => o.id === createdId)!;
      return { report: { added: await summary(object, document) }, notice: `${name} 추가` };
    }
    try {
      const joined = await change(studio, async () => ({
        edit: { type: "joinObjects", ids: [host.id, createdId!], operation: "union" } as Edit,
      }));
      studio.select(joined.createdId!);
      const object = joined.document.project.objects.find((o) => o.id === joined.createdId)!;
      return { report: { added: await summary(object, joined.document) }, notice: `${host.name}에 ${name} 붙이기` };
    } catch (reason) {
      throw new Error(`'${name}'을 만들었지만 '${host.name}'에 붙이지 못했습니다: ${String(reason)}. place_object로 자리를 옮겨 join_objects로 합치거나 undo로 지우세요`);
    }
  },

  async set_wheel_size(args, studio) {
    const given = MEASURES.filter(([key]) => numberArg(args, key) !== undefined);
    if (!given.length) throw new Error("바꿀 치수를 하나 이상 주세요");
    const { target, generator } = await change(studio, async (doc) => {
      const found = findTarget(findObject(doc, textArg(args, "object"), studio.selectedIds), textArg(args, "part"));
      const target = foundationOf(found);
      const generator = await resized(target.part.generator, args);
      return { target, generator, edit: { type: "replaceObject", object: changed(target, { generator }) } };
    });
    return {
      report: {
        name: target.part.name,
        measured: tidy(generator.type === "wheel" && (await wheelSize(generator))),
        ...(target.path.length && { note: "붙인 파트와 구멍은 제자리에 있습니다. look으로 이음매를 확인하고 필요하면 place_object로 맞추세요" }),
      },
      notice: `${target.part.name} ${given.map(([key, , label]) => `${label} ${numberArg(args, key)} mm`).join(", ")}`,
    };
  },

  async change_shape(args, studio) {
    const patch = recordArg(args, "shape");
    if (!patch || !Object.keys(patch).length) throw new Error("shape에 바꿀 값을 하나 이상 주세요");
    const { target, generator } = await change(studio, async (doc) => {
      const target = findTarget(findObject(doc, textArg(args, "object"), studio.selectedIds), textArg(args, "part"));
      const before = target.part.generator;
      const { type } = before;
      if (type === "boolean") throw new Error("합친 객체입니다. part로 고칠 파트를 정해 주세요");
      if (type === "sculpted") throw new Error("손으로 빚은 객체는 값으로 바꿀 수 없습니다. 앱에서 빚기 전으로 되돌린 뒤 바꿀 수 있습니다");
      let generator = overlay(before, patch);
      if (before.type === "wheel" && generator.type === "wheel") generator = await api.keepWheelSizes(before, generator);
      return { target, generator, edit: { type: "replaceObject", object: changed(target, { generator }) } };
    });
    return { report: { name: target.part.name, shape: tidy(await describe(generator)) }, notice: `${target.part.name} 모양 변경` };
  },

  async place_object(args, studio) {
    const [position, moveBy, rotation] = ["position", "moveBy", "rotationDeg"].map((key) => vectorArg(args, key));
    const name = textArg(args, "name");
    if (!position && !moveBy && !rotation && !name) throw new Error("바꿀 위치, 회전, 이름 가운데 하나를 주세요");
    const { target, next } = await change(studio, async (doc) => {
      const target = findTarget(findObject(doc, textArg(args, "object"), studio.selectedIds), textArg(args, "part"));
      if (target.path[target.path.length - 1] === 0 && (position || moveBy || rotation)) {
        throw new Error("바탕이 되는 첫 파트는 따로 옮길 수 없습니다. 객체 전체를 옮기거나 다른 파트를 옮기세요");
      }
      const { transform } = target.part;
      const from = position ?? transform.position;
      const next = {
        name: name ?? target.part.name,
        transform: {
          position: from.map((v, i) => v + (moveBy?.[i] ?? 0)) as typeof from,
          rotationQuaternion: rotation ? quaternionOf(rotation) : transform.rotationQuaternion,
        },
      };
      return { target, next, edit: { type: "replaceObject", object: changed(target, next) } };
    });
    const moved = position || moveBy || rotation;
    return {
      report: tidy({ name: next.name, position: next.transform.position, rotationDeg: degreesOf(next.transform) }),
      notice: moved ? `${next.name} 배치 변경` : `${target.part.name}의 이름을 ${next.name}(으)로 변경`,
    };
  },

  async duplicate_object(args, studio) {
    const { createdId, document } = await change(studio, async (doc) => ({
      edit: { type: "duplicateObject", id: findObject(doc, textArg(args, "object"), studio.selectedIds).id },
    }));
    studio.select(createdId!);
    const object = document.project.objects.find((o) => o.id === createdId)!;
    return { report: { added: object.name, id: object.id, position: tidy(object.transform.position) }, notice: `${object.name} 복제` };
  },

  async delete_object(args, studio) {
    const wanted = textArg(args, "object");
    if (wanted === undefined) throw new Error("지울 객체를 정해 주세요");
    const { target } = await change(studio, async (doc) => {
      const target = findTarget(findObject(doc, wanted, []), textArg(args, "part"));
      const { object, path } = target;
      if (!path.length) return { target, edit: { type: "deleteObject", id: object.id } as Edit };
      if (path[path.length - 1] === 0) throw new Error("바탕이 되는 첫 파트는 뺄 수 없습니다");
      const generator = withPart(object.generator, path, null);
      return { target, edit: { type: "replaceObject", object: grounded(object, { ...object, generator }) } as Edit };
    });
    return { report: `${target.part.name}을(를) 지웠습니다. undo로 되돌릴 수 있습니다`, notice: `${target.part.name} 지우기` };
  },

  async join_objects(args, studio) {
    const names = args.objects;
    const operation = args.operation;
    if (!Array.isArray(names) || names.length < 2) throw new Error("objects에 객체를 두 개 이상 주세요");
    if (operation !== "union" && operation !== "difference") throw new Error("operation은 union이나 difference입니다");
    const { createdId, document } = await change(studio, async (doc) => ({
      edit: { type: "joinObjects", ids: names.map((name) => findObject(doc, String(name), []).id), operation },
    }));
    studio.select(createdId!);
    const object = document.project.objects.find((o) => o.id === createdId)!;
    return { report: await summary(object, document), notice: `${object.name} ${operation === "union" ? "합치기" : "빼기"}` };
  },

  async continue_as_points(args, studio) {
    const { target, generator } = await change(studio, async (doc) => {
      const found = findTarget(findObject(doc, textArg(args, "object"), studio.selectedIds), textArg(args, "part"));
      const target = foundationOf(found);
      const generator = await api.intoFreeform(target.part.generator);
      return { target, generator, edit: { type: "replaceObject", object: changed(target, { generator }) } };
    });
    return { report: { name: target.part.name, shape: tidy(await describe(generator)) }, notice: `${target.part.name}을(를) 점으로 옮기기` };
  },

  async separate_object(args, studio) {
    const { before, document } = await change(studio, async (doc) => {
      const { id } = findObject(doc, textArg(args, "object"), studio.selectedIds);
      return { before: new Set(doc.project.objects.map((o) => o.id)), edit: { type: "separateObject", id } };
    });
    const parts = document.project.objects.filter((o) => !before.has(o.id)).map(({ id, name }) => ({ id, name }));
    return { report: { separated: parts }, notice: `${parts.map((p) => p.name).join(", ")}(으)로 나누기` };
  },

  async fit_lid(args, studio) {
    const { vessel, lid, createdId, document } = await change(studio, async (doc) => {
      const vessel = findObject(doc, textArg(args, "vessel"), studio.selectedIds);
      const wanted = textArg(args, "lid");
      const lid = wanted === undefined ? null : findObject(doc, wanted, []).id;
      return { vessel, lid, edit: { type: "fitLid", vessel: vessel.id, lid } };
    });
    const object = document.project.objects.find((o) => o.id === (createdId ?? lid))!;
    return { report: await summary(object, document), notice: `${vessel.name}에 ${object.name} 맞추기` };
  },

  async pierce_object(args, studio) {
    const where = textArg(args, "where") as PierceSpot["where"];
    if (!["wall", "floor", "top"].includes(where)) throw new Error("where는 wall, floor, top 가운데 하나입니다");
    const diameterMm = numberArg(args, "diameterMm");
    if (diameterMm === undefined) throw new Error("diameterMm을 주세요");
    const heightMm = numberArg(args, "heightMm");
    if (where === "wall" && heightMm === undefined) throw new Error("옆벽을 뚫을 때는 heightMm을 주세요");
    const repeat = numberArg(args, "repeat") ?? 1;
    const { object } = await change(studio, async (doc) => {
      const object = findObject(doc, textArg(args, "object"), studio.selectedIds);
      const spot = await surfaceAt(object.generator, {
        where,
        heightMm: heightMm ?? 0,
        angleDeg: numberArg(args, "angleDeg") ?? 90,
        distanceMm: numberArg(args, "distanceMm") ?? 0,
      });
      return { object, edit: { type: "pierceObject", id: object.id, ...spot, diameterMm, repeat } };
    });
    return {
      report: `${object.name}에 지름 ${diameterMm} mm 구멍 ${repeat}개를 냈습니다`,
      notice: `${object.name}에 구멍 ${repeat}개`,
    };
  },

  async set_clay(args, studio) {
    const { clay } = await change(studio, async (doc) => {
      const old = doc.project.clay;
      const percent = (key: string) => {
        const value = numberArg(args, key);
        return value === undefined ? undefined : value / 100;
      };
      const clay = {
        ...old,
        name: textArg(args, "name") ?? old.name,
        dryingRate: percent("dryingPercent") ?? old.dryingRate,
        firingRate: percent("firingPercent") ?? old.firingRate,
        densityGPerCm3: numberArg(args, "densityGPerCm3") ?? old.densityGPerCm3,
        firedColor: textArg(args, "firedColor") ?? old.firedColor,
        expansion: numberArg(args, "expansion") ?? old.expansion,
      };
      return { clay, edit: { type: "setClay", clay } };
    });
    const total = 1 - (1 - clay.dryingRate) * (1 - clay.firingRate);
    return { report: tidy({ name: clay.name, totalShrinkagePercent: total * 100 }), notice: `점토 ${clay.name} 값 변경` };
  },

  async set_glaze(args, studio) {
    const { coats } = args;
    if (!Array.isArray(coats)) throw new Error("coats에 입힐 유약을 순서대로 주세요. 모두 벗기려면 []");
    const { object, next, document } = await change(studio, async (doc) => {
      const object = findObject(doc, textArg(args, "object"), studio.selectedIds);
      const next: Coat[] = coatsFrom(coats, object, await shelf());
      return { object, next, edit: { type: "replaceObject", object: { ...object, coats: next } } };
    });
    const names = next.map(({ glaze }) => glaze.name).join(", ");
    return {
      report: tidy({ name: object.name, glaze: next.map((coat) => coatReport(coat, kilnOf(document, object))) }),
      notice: names ? `${object.name}에 ${names} 입히기` : `${object.name}의 유약 벗기기`,
    };
  },

  calculate_glaze: (args, studio) =>
    read(studio, async (doc) => {
      const kiln = kilnOf(doc);
      const wanted = { ...kiln, firing: firingFrom(recordArg(args, "firing") ?? {}, kiln.firing, firingText) };
      const layer = args.thicknessMm === undefined ? DEFAULT_LAYER : layerFrom(args);
      const report = glazeReport(glazeFrom(args.glaze, await shelf()), wanted, layer);
      return { report: tidy({ firing: firingReport(wanted.firing), glaze: report }) };
    }),

  async set_firing(args, studio) {
    const wanted = textArg(args, "object");
    if (wanted === undefined) {
      if (args.followProject !== undefined) throw new Error("followProject는 object와 함께 주세요");
      const { firing } = await change(studio, async (doc) => {
        const firing = firingFrom(args, doc.project.firing, firingText);
        return { firing, edit: { type: "setFiring", firing } };
      });
      return { report: firingReport(firing), notice: `소성을 ${firingText(firing)}(으)로` };
    }
    const { object, firing } = await change(studio, async (doc) => {
      const object = findObject(doc, wanted, studio.selectedIds);
      const firing = args.followProject === true ? null : firingFrom(args, object.firing ?? doc.project.firing, firingText);
      return { object, firing, edit: { type: "replaceObject", object: { ...object, firing } } };
    });
    return {
      report: tidy({ name: object.name, firing: firing ? firingReport(firing) : "프로젝트의 소성을 따릅니다" }),
      notice: firing ? `${object.name}만 ${firingText(firing)}` : `${object.name}을(를) 프로젝트 소성으로`,
    };
  },

  async set_texture(args, studio) {
    const { textures } = args;
    if (!Array.isArray(textures)) throw new Error("textures에 새길 문양을 순서대로 주세요. 모두 없애려면 []");
    const { object, next } = await change(studio, async (doc) => {
      const object = findObject(doc, textArg(args, "object"), studio.selectedIds);
      const next = texturesFrom(textures, object.generator, object.textures);
      return { object, next, edit: { type: "replaceObject", object: { ...object, textures: next } } };
    });
    return {
      report: tidy({ name: object.name, textures: next.map(textureReport) }),
      notice: next.length ? `${object.name}에 ${next.map(textureName).join(", ")} 새기기` : `${object.name}의 문양 없애기`,
    };
  },

  async set_touch(args, studio) {
    const { object, touch } = await change(studio, async (doc) => {
      const object = findObject(doc, textArg(args, "object"), studio.selectedIds);
      const touch = touchFrom(args, object);
      return { object, touch, edit: { type: "replaceObject", object: { ...object, touch } } };
    });
    const limits = touch && (await api.touchLimits(object.generator));
    return {
      report: tidy({ name: object.name, touch: touch ?? "반듯합니다", ...(limits && { mostMm: limits }) }),
      notice: touch ? `${object.name}에 손맛 주기 (${touchText(touch, hasCoils(object.generator))})` : `${object.name}을(를) 반듯하게`,
    };
  },

  async set_mold(args, studio) {
    const bed = bedFrom(args);
    const wanted = textArg(args, "object");
    const { object: _object, printerBedMm: _bed, ...settings } = args;
    if (bed !== undefined && !Object.keys(settings).length) {
      // 프린터만 바꾸는 것은 편집이 아니다. 객체를 정해 주었는데 몰드가 없으면 아래에서 만든다.
      const target = await read(studio, async (doc) => {
        if (wanted === undefined && !studio.selectedIds.length) return null;
        const object = findObject(doc, wanted, studio.selectedIds);
        const { mold } = object;
        if (!mold) return null;
        const report = await api.moldReport(object.generator, mold, doc.project.clay, bed);
        return { name: object.name, mold: moldSummary(mold, report, bed) };
      });
      if (target || wanted === undefined) {
        studio.setBed(bed);
        return { report: tidy(target ?? { printerBedMm: bed }), notice: `프린터 출력 폭 ${bed} mm` };
      }
    }
    if (args.remove === true) {
      const { object } = await change(studio, async (doc) => {
        const object = findObject(doc, wanted, studio.selectedIds);
        if (!object.mold) throw new Error(`'${object.name}'에는 몰드가 없습니다`);
        return { object, edit: { type: "replaceObject", object: { ...object, mold: null } } };
      });
      return { report: `${object.name}의 몰드를 없앴습니다`, notice: `${object.name}의 몰드 없애기` };
    }
    const bedMm = bed ?? studio.bedMm;
    const { object, mold, report } = await change(studio, async (doc) => {
      const object = findObject(doc, wanted, studio.selectedIds);
      if (!canMold(object.generator)) {
        throw new Error(`'${object.name}'은(는) 몰드를 만들 수 없습니다. 물레 기물, 볼, 원통, 둥근 바닥의 코일처럼 둥근 기물만 되고 손으로 빚은 기물은 안 됩니다`);
      }
      const mold = moldFrom(args, object.mold);
      // 만들 수 없는 치수는 문서에 넣기 전에 이유와 함께 거절한다.
      const report = await api.moldReport(object.generator, mold, doc.project.clay, bedMm);
      return { object, mold, report, edit: { type: "replaceObject", object: { ...object, mold } } };
    });
    if (bed !== undefined) studio.setBed(bed);
    studio.showMold(object.id);
    return {
      report: tidy({ name: object.name, mold: moldSummary(mold, report, bedMm) }),
      notice: `${object.name}의 석고 몰드 ${object.mold ? "변경" : "만들기"}`,
    };
  },

  undo: (args, studio) => step(args, studio, "undo"),
  redo: (args, studio) => step(args, studio, "redo"),

  async save_project(_, studio) {
    const path = await read(studio, async (doc) => doc.path);
    const saving = studio.enqueue(async () => studio.accept(await api.saveProject(false)));
    if (path !== null) {
      await saving;
      return { report: `저장했습니다: ${path}` };
    }
    // 위치를 고르는 동안 대화가 멈춰 있지 않게 기다리지 않는다. 실패는 저장 안 됨 표시로 남는다.
    saving.catch(() => {});
    return { report: "앱에 저장 위치를 고르는 창을 띄웠습니다. 사용자가 위치를 고르면 저장됩니다" };
  },
};

function touchFrom(args: Args, { name, generator, touch }: SceneObject): Touch | null {
  if (args.remove === true) return null;
  if (!takesTouch(generator)) throw new Error(`'${name}'에는 손맛을 줄 수 없습니다. 벽을 세운 기물의 몸통에만 됩니다`);
  const next = { ...(touch ?? startTouch(generator)) };
  for (const key of ["swayMm", "rimMm", "coil"] as const) next[key] = numberArg(args, key) ?? next[key];
  if (numberArg(args, "coil") !== undefined && !hasCoils(generator)) throw new Error("coil은 코일 기물에만 씁니다");
  return args.again === true ? shaken(next) : next;
}

async function step(args: Args, studio: Studio, way: "undo" | "redo"): Promise<Outcome> {
  const steps = numberArg(args, "steps") ?? 1;
  const [flag, label] = way === "undo" ? (["canUndo", "실행 취소"] as const) : (["canRedo", "다시 실행"] as const);
  await studio.idle();
  const done = await read(studio, async (doc) => {
    const known = studio.ledger.before(doc);
    const changes = known ? await changesBetween(known, doc.project) : [];
    if (changes.length) {
      studio.ledger.learn(doc);
      throw new Error(`${label}하지 않았습니다. 마지막 편집은 사용자가 직접 한 것입니다: ${changes.join("; ")}. 사용자가 이것까지 되돌리길 바랄 때만 다시 부르세요`);
    }
    let count = 0;
    for (; count < steps && doc[flag]; count++) doc = await api[way](doc.revision);
    studio.accept(doc);
    studio.ledger.jumped(doc);
    return count;
  });
  if (!done) throw new Error(`${label}할 편집이 없습니다`);
  return { report: `${done}번 ${label}했습니다`, notice: `${label} ${done}번` };
}

/** 앱의 대화 패널이 쓰는 길. Claude에게는 없는 도구다. */
export const TURN = {
  /** 말을 보내기 직전의 상황. 그동안 직접 바꾼 것과 지금 고른 것을 함께 알린다. */
  async begin(talk: string, fresh: boolean, studio: Studio) {
    await studio.idle();
    return read(studio, async (doc) => {
      const { ledger } = studio;
      const known = ledger.begin(doc, talk, fresh);
      const { objects } = doc.project;
      return {
        changes: known ? await changesBetween(known, doc.project) : [],
        context: {
          project: doc.project.name,
          selected: objects.filter((o) => studio.selectedIds.includes(o.id)).map((o) => o.name),
          all: objects.map((o) => o.name),
          ...(await situation(doc, known)),
        },
      };
    });
  },
  // 멈춘 뒤에도 하던 편집은 끝나므로 줄을 서서 센다.
  end: (studio: Studio) => read(studio, async () => studio.ledger.end()),
  /** 답 하나가 바꾼 것을 한 번에 되돌린다. 그 뒤에 다른 편집이 있으면 하지 않는다. */
  async undo(steps: number, revision: number, studio: Studio) {
    await studio.idle();
    return read(studio, async (doc) => {
      if (doc.revision !== revision) throw new Error("그 뒤에 바뀐 것이 있어 한 번에 되돌릴 수 없습니다. 실행 취소를 써 주세요");
      for (let left = steps; left > 0 && doc.canUndo; left--) doc = await api.undo(doc.revision);
      studio.accept(doc);
    });
  },
};

export async function callTool(name: string, args: Args, studio: Studio): Promise<Outcome> {
  if (!Object.hasOwn(TOOLS, name)) throw new Error(`모르는 도구입니다: ${name}`);
  return TOOLS[name](args ?? {}, studio);
}
