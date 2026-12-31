import type { Clay, CoilRowView, Fact, Firing, Generator, Making, PieceSummary, SceneObject, Size } from "../../bridge/model";
import type { Caution } from "../inspector/cautions";
import { formingScale } from "../mold/mold";
import { foundation } from "../objects/presets";
import { textureName } from "../texture/texture";
import { attachedText, coatFacts, firingFacts, flowNote, mm, rangeText, sizeText, weightText } from "../worksheet/worksheet";
import type { Shown } from "../viewport/scene";
import { additions, clayOn, cutPieces, pieceOn, rolledCoils, rolledSlabs, slabsFor, spreadAt, thickBowl, TINT, upTo, type Work } from "./stages";

/** 따라 만드는 한 단계. 치수는 말하지 않으면 성형 크기다. */
export interface Step {
  /** 기물을 조금 고쳐도 그대로인 이름. 끝낸 단계를 기억하는 데 쓴다. */
  key: string;
  title: string;
  /** 하는 차례대로. */
  todo: string[];
  facts: Fact[];
  /** 재단할 조각. */
  pieces?: PieceSummary[];
  /** 코일 줄마다의 길이. `from`은 첫 줄의 번호. */
  coils?: { from: number; lengthsMm: number[]; diametersMm: number[] };
  /** 치수 아래에 덧붙이는 설명. */
  notes: string[];
  /** 그르치기 쉬운 곳. */
  cautions: string[];
  /** 다음으로 넘어가도 되는 때. */
  until?: string;
  scene: Shown[];
  /** 작업대에 늘어놓은 흙은 그것에, 기물은 다 섰을 때의 크기에 화면을 맞춘다. */
  view: "table" | "piece";
}

export interface Subject {
  object: SceneObject;
  making: Making;
  clay: Clay;
  firing: Firing;
  /** 코일 기물의 줄들. 완성 크기다. */
  rows: CoilRowView[] | null;
  cautions: Caution[];
}

/** 넉넉히 준비하는 흙의 비율. 작업 지시서의 처음 값과 같다. */
const SPARE = 1.1;
/** 한 번에 이만큼 쌓고 굳히며 올린다. */
const ROWS_AT_ONCE = 5;
const MAX_LIFTS = 4;
/** 자유형 벽을 한 번에 올리는 높이(성형 크기). */
const LIFT_MM = 60;

/** 이 기물을 따라 만드는 안내가 없으면 그 까닭. */
export function notYet({ generator, mold }: SceneObject): string | null {
  if (mold) return "석고 몰드로 뜨는 기물의 제작 가이드는 아직 없습니다. 작업 지시서를 써 주세요.";
  switch (foundation(generator).type) {
    case "wheel":
      return "물레 기물의 제작 가이드는 아직 없습니다. 작업 지시서와 단면 도안을 써 주세요.";
    case "sweep":
    case "spout":
    case "feet":
      return "기물에 붙이면 그 기물의 가이드에 함께 나옵니다.";
    case "box":
    case "cylinder": {
      const shape = foundation(generator) as Extract<Generator, { type: "box" | "cylinder" }>;
      return shape.wallMm === null ? "속이 찬 기물의 제작 가이드는 아직 없습니다. 속 비우기를 켜 주세요." : null;
    }
    default:
      return null;
  }
}

const fact = (label: string, value: string, strong = false): Fact => ({ label, value, strong });
const JOIN = "붙일 두 면을 빗이나 칼끝으로 긁고 흙물을 바른 뒤, 살짝 흔들며 눌러 붙입니다.";

export function stepsOf(subject: Subject): Step[] {
  const { object, making, clay, rows, cautions } = subject;
  const { inspection } = making;
  const k = formingScale(clay);
  const base = foundation(object.generator);
  const told = (...kinds: Caution["kind"][]) => cautions.filter(({ kind }) => kinds.includes(kind)).map(({ text }) => text);
  const piece = (generator: Generator, scale = k, more?: Partial<Shown>) => [pieceOn(object, generator, scale, more)];
  const worn = { touch: object.touch };
  const steps: Step[] = [];
  const add = (step: Omit<Step, "facts" | "notes" | "cautions" | "view"> & Partial<Step>) => steps.push({ facts: [], notes: [], cautions: [], view: "piece", ...step });

  const prepare = (tools: string, ...facts: Fact[]) => {
    const need = inspection.clayMassG * SPARE;
    const volume = inspection.clayVolumeCm3 * SPARE * 1000;
    add({
      key: "prepare",
      title: "흙과 도구 준비하기",
      todo: ["흙을 고루 주물러 공기를 빼고 굳기를 맞춥니다.", `도구를 챙깁니다: ${tools}.`],
      facts: [fact("흙", `${weightText(need)} (10% 넉넉히)`, true), fact("점토", clay.name), ...facts],
      scene: [{ ...clayOn(object, "lump", base), lumpMm: Math.cbrt((6 * volume) / Math.PI) }],
      view: "table",
    });
  };
  const slabs = slabsFor(making.pieces);
  const rollAndCut = () => {
    const thick = slabs.map(({ thicknessMm }) => mm(thicknessMm)).join(", ");
    add({
      key: "roll",
      title: "판 밀기",
      todo: [
        "두께가 같은 막대 두 개를 양옆에 놓고, 천 위에서 가운데부터 바깥으로 밉니다.",
        "몇 번 밀 때마다 판을 돌리고 뒤집습니다. 한 방향으로만 밀면 마르면서 그쪽으로 휩니다.",
        "고무칼로 양면을 쓸어 눌러 줍니다.",
      ],
      facts: slabs.map(({ widthMm, depthMm, thicknessMm }) => fact(`두께 ${mm(thicknessMm)} mm`, `약 ${Math.ceil(widthMm / 10) * 10} × ${Math.ceil(depthMm / 10) * 10} mm`, true)),
      cautions: slabs.length > 1 ? [`두께가 다른 판이 ${slabs.length}장입니다 (${thick} mm). 섞이지 않게 표시해 두세요.`] : [],
      until: "판을 들어도 축 늘어지지 않을 만큼 꾸덕해질 때까지 둡니다.",
      scene: rolledSlabs(object, slabs),
      view: "table",
    });
    add({
      key: "cut",
      title: "조각 재단하기",
      todo: ["1:1 도안을 판 위에 놓고 윤곽을 옮깁니다.", "칼을 곧게 세워 한 번에 자르고, 맞붙을 가장자리는 바로 긁어 둡니다."],
      pieces: making.pieces,
      notes: [...new Set(making.pieces.flatMap(({ note }) => note ?? []))],
      scene: cutPieces(object, slabs),
      view: "table",
    });
  };
  /** 바닥만 있는 모습. */
  const floorOnly = (floorMm: number) => piece(upTo(base, floorMm, inspection.finished));

  switch (base.type) {
    case "extrusion":
      prepare("밀대, 두께 막대, 칼, 고무칼");
      rollAndCut();
      add({
        key: "edge",
        title: "가장자리 다듬기",
        todo: ["젖은 스펀지로 자른 모서리를 둥글게 쓸어 줍니다.", "판 두 장 사이에 끼워 뒤집어 뒷면도 다듬습니다."],
        facts: [fact("판 두께", `${mm(base.thicknessMm * k)} mm`, true)],
        scene: piece(base, k, worn),
      });
      break;
    case "tray":
    case "box":
    case "cylinder": {
      prepare("밀대, 두께 막대, 칼, 자, 빗, 흙물, 스펀지");
      rollAndCut();
      const { wallMm, floorMm } = making;
      const lean = base.type === "tray" ? Math.round(base.leanDeg) : 0;
      const divided = base.type === "tray" ? base.dividers : null;
      add({
        key: "walls",
        title: "바닥에 벽 세우기",
        todo: [
          "바닥 조각을 판 위에 놓고 벽이 앉을 자리를 긁습니다.",
          base.type === "cylinder" ? "벽 조각을 둥글게 말아 이음매를 맞춥니다." : "벽을 하나씩 세우고 모서리를 맞춥니다.",
          JOIN,
          "안쪽 이음매마다 가는 코일을 눌러 넣고 문질러 메웁니다.",
        ],
        facts: [
          ...(wallMm ? [fact("벽 두께", `${rangeText(wallMm)} mm`)] : []),
          ...(floorMm === null ? [] : [fact("바닥 두께", `${mm(floorMm)} mm`)]),
          fact("높이", `${mm(base.heightMm * k)} mm`, true),
          ...(lean ? [fact("벽 기울기", `${lean > 0 ? "바깥" : "안"}으로 ${Math.abs(lean)}°`, true)] : []),
        ],
        cautions: told("droop"),
        scene: piece(base.type === "tray" ? { ...base, dividers: null } : base, k, worn),
      });
      if (divided) {
        add({
          key: "dividers",
          title: "칸막이 세우기",
          todo: ["바닥과 벽에 칸막이 자리를 표시하고 긁습니다.", JOIN, "양쪽 이음매를 가는 코일로 메우고, 윗면을 스펀지로 둥글립니다."],
          facts: [
            fact("칸", `${divided.cuts.length + 1}칸`),
            fact("높이", `${mm(divided.heightMm * k)} mm (바닥 밑에서)`, true),
            fact("두께", `${mm(divided.thicknessMm * k)} mm`),
          ],
          cautions: ["칸막이가 벽보다 먼저 마르면 이음매가 벌어집니다. 벽과 같은 굳기일 때 붙입니다."],
          scene: piece(base, k, worn),
        });
      }
      break;
    }
    case "coil": {
      const { lengthsMm, diametersMm } = inspection.coils!;
      const thick: [number, number] = [Math.min(...diametersMm), Math.max(...diametersMm)];
      const total = lengthsMm.reduce((a, b) => a + b, 0);
      prepare("손물레, 밀대, 칼, 빗, 흙물, 고무칼");
      add({
        key: "base",
        title: "바닥 만들기",
        todo: ["흙을 고른 두께로 밀어 손물레 가운데에 놓습니다.", "도안이나 컴퍼스로 둘레를 그려 자르고, 첫 줄이 앉을 가장자리를 긁습니다."],
        facts: [fact("바닥 두께", `${mm(base.baseMm * k)} mm`, true)],
        scene: floorOnly(base.baseMm),
      });
      add({
        key: "coils",
        title: "코일 밀기",
        todo: ["손가락을 벌려 가운데에서 바깥으로 굴리며 고른 굵기로 밉니다.", "한 번에 쓸 만큼만 밀고, 나머지는 젖은 천으로 덮어 둡니다."],
        facts: [
          fact("굵기", `지름 ${rangeText(thick)} mm`, true),
          fact("모두", `${lengthsMm.length}줄 · ${(total / 1000).toFixed(2)} m`),
          fact("가장 긴 줄", `${Math.round(Math.max(...lengthsMm))} mm`),
        ],
        scene: rolledCoils(object, lengthsMm, diametersMm),
        view: "table",
      });
      lifts(rows!, base.smoothed).forEach(({ from, to, cutMm, todo }, i, all) => {
        const last = cutMm === null;
        const top = (cutMm ?? inspection.finished.height) * k;
        const bottom = (all[i - 1]?.cutMm ?? 0) * k;
        add({
          key: `lift${i + 1}`,
          title: `${from}${to > from ? `–${to}` : ""}번째 줄 쌓기`,
          todo,
          facts: [fact("여기까지 높이", `약 ${Math.round(top)} mm`, true)],
          coils: { from, lengthsMm: lengthsMm.slice(from - 1, to), diametersMm: diametersMm.slice(from - 1, to) },
          cautions: droopWithin(cautions, bottom, last ? Infinity : top),
          until: last ? undefined : "아랫줄이 윗줄의 무게를 버틸 만큼 꾸덕해질 때까지 둡니다. 입구는 젖은 천으로 덮어 둡니다.",
          scene: piece(last ? base : upTo(base, cutMm, inspection.finished), k, worn),
        });
      });
      break;
    }
    case "bowl": {
      prepare("스펀지, 고무칼, 젖은 천");
      const open = thickBowl(base, 2.4);
      const half = thickBowl(base, 1.5);
      add({
        key: "open",
        title: "가운데 눌러 열기",
        todo: ["흙을 둥글려 한 손에 올립니다.", "엄지를 가운데에 넣고, 바닥 두께만 남을 때까지 천천히 누릅니다."],
        facts: [fact("남길 바닥", `${mm(base.wallMm * k)} mm보다 조금 두껍게`, true)],
        scene: piece(open),
      });
      add({
        key: "pinch",
        title: "돌리며 벽 펴기",
        todo: ["엄지와 손가락으로 벽을 집고, 조금씩 돌리며 아래에서 위로 올라옵니다.", "바퀴마다 두께가 고른지 손끝으로 확인합니다.", "입구가 갈라지면 젖은 손끝으로 바로 문질러 붙입니다."],
        facts: [fact("이때 벽", `약 ${mm(half.wallMm * k)} mm`)],
        cautions: told("droop"),
        until: "벽이 벌어지며 주저앉으려 하면 엎어 두고 꾸덕해지기를 기다립니다.",
        scene: piece(half),
      });
      add({
        key: "size",
        title: "치수 맞추고 입구 다듬기",
        todo: ["마지막 두께까지 펴며 지름과 높이를 잽니다.", "입구를 고르게 자르고 젖은 스펀지로 둥글립니다.", base.footMm > 0 ? "바닥을 가볍게 두드려 평평하게 앉힙니다." : "둥근 바닥은 링이나 천 위에 받쳐 둡니다."],
        facts: [fact("지름", `${mm(base.diameterMm * k)} mm`, true), fact("높이", `${mm(base.heightMm * k)} mm`, true), fact("벽 두께", `${mm(base.wallMm * k)} mm`, true)],
        scene: piece(base, k, worn),
      });
      break;
    }
    case "freeform": {
      prepare("손물레, 밀대, 칼, 빗, 흙물, 고무칼");
      add({
        key: "base",
        title: "바닥 만들기",
        todo: ["흙을 고른 두께로 밀고, 바닥 둘레를 그려 자릅니다.", "벽이 앉을 가장자리를 긁습니다."],
        facts: [fact("바닥 두께", `${mm(base.floorMm * k)} mm`, true), fact("바닥 크기", spreadText(spreadAt(base, 0).map((v) => v * k)))],
        scene: floorOnly(base.floorMm),
      });
      const height = Math.max(...base.rings[base.rings.length - 1].map((p) => p[1]));
      const count = Math.min(MAX_LIFTS, Math.ceil((height * k) / LIFT_MM));
      for (let i = 1; i <= count; i++) {
        const last = i === count;
        const top = (height * i) / count;
        add({
          key: `lift${i}`,
          title: count === 1 ? "벽 올리기" : `벽 올리기 ${i}/${count}`,
          todo: [
            i === 1 ? "코일이나 띠로 자른 판을 바닥 둘레에 세웁니다." : "윗면을 다시 긁고 흙물을 발라 이어 올립니다.",
            "안팎의 이음매를 위아래로 문질러 메우고, 고무칼로 모양을 잡습니다.",
            "앞과 옆에서 화면과 견주며 둘레를 잽니다.",
          ],
          facts: [
            fact("여기까지 높이", `약 ${Math.round(top * k)} mm`, true),
            fact("그 높이의 겉", spreadText(spreadAt(base, top).map((v) => v * k)), true),
            ...(making.wallMm ? [fact("벽 두께", `${rangeText(making.wallMm)} mm`)] : []),
          ],
          cautions: droopWithin(cautions, (height * k * (i - 1)) / count, last ? Infinity : top * k),
          until: last ? undefined : "벽이 윗부분의 무게를 버틸 만큼 꾸덕해질 때까지 둡니다.",
          scene: piece(last ? base : upTo(base, top, inspection.finished), k, worn),
        });
      }
      break;
    }
    case "lid": {
      prepare("밀대, 두께 막대, 칼, 빗, 흙물, 컴퍼스");
      const facts = [fact("판 두께", `${mm(base.thicknessMm * k)} mm`, true), fact("턱 깊이", `${mm(base.flangeMm * k)} mm`), fact("입구와의 틈", `한쪽 ${mm(base.clearanceMm * k)} mm`, true)];
      add({
        key: "cover",
        title: "덮개와 턱 만들기",
        todo: ["판을 밀어 입구보다 넓게 자릅니다.", "입구 안쪽에 들어갈 턱을 띠로 말아 밑면에 붙입니다.", JOIN],
        facts,
        cautions: ["기물과 같은 흙으로, 같은 날 만들어 함께 말려야 크기가 맞습니다."],
        scene: piece({ ...base, knobMm: null }, k),
      });
      if (base.knobMm !== null) {
        add({
          key: "knob",
          title: "꼭지 붙이기",
          todo: ["덮개가 꼭지 무게에 처지지 않을 만큼 꾸덕해지면 가운데를 긁습니다.", JOIN],
          facts: [fact("꼭지 지름", `${mm(base.knobMm * k)} mm`, true)],
          scene: piece(base, k),
        });
      }
    }
  }

  const added = additions(object.generator);
  const marks = (generator: Generator, more: Partial<Shown>) => {
    const { textures } = object;
    if (!textures.length) return;
    add({
      key: "texture",
      title: "문양 새기기",
      todo: ["표면이 손에 묻지 않으면서 눌리는 굳기일 때 새깁니다.", "안쪽을 손으로 받치고 고른 힘으로 누릅니다. 못 쓰는 흙판에 먼저 시험해 보세요."],
      facts: textures.map((texture) => fact(textureName(texture), `깊이 ${mm(texture.depthMm * k)} mm`)),
      notes: slabs.length && textures.some(({ pattern }) => pattern.type === "cloth") ? ["천 자국은 재단한 판일 때 눌러 두고 세워도 됩니다."] : [],
      scene: piece(generator, k, { ...more, textures }),
    });
  };
  // 붙인 것에 걸리지 않게 문양부터 새긴다. 빚으면 뭉개지므로 그때는 맨 나중이다.
  const sculpted = added.some(({ work }) => work === "sculpt");
  if (!sculpted) marks(base, worn);
  const dressed = sculpted ? worn : { ...worn, textures: object.textures };
  for (const { work, names, generator } of added) {
    add({ ...workStep(work, names, making), cautions: work === "feet" ? told("tip") : work === "cut" || work === "spout" ? told("spill") : work === "sculpt" ? told("cross") : [], scene: piece(generator, k, dressed) });
  }
  if (sculpted) marks(object.generator, worn);

  const finished = (scale: number, more: Partial<Shown>) => piece(object.generator, scale, { ...worn, textures: object.textures, ...more });
  const dried = 1 / (1 - clay.firingRate);
  const times = ({ width, height, depth }: Size, by: number) => sizeText({ width: width * by, height: height * by, depth: depth * by });
  add({
    key: "dry",
    title: "천천히 말리기",
    todo: ["비닐을 느슨하게 덮어 그늘에서 말립니다. 가장자리와 붙인 자리가 먼저 마르지 않게 합니다.", "겉이 하얘지고 볼에 대어 차갑지 않으면 다 마른 것입니다."],
    facts: [fact("마른 크기", times(inspection.finished, dried), true), fact("건조 수축", `${Math.round(clay.dryingRate * 1000) / 10}%`)],
    cautions: told("void", "lumpy"),
    scene: finished(dried, { tint: TINT.dry }),
  });
  add({
    key: "bisque",
    title: "초벌하기",
    todo: ["완전히 마른 기물만 가마에 넣습니다. 초벌에서는 서로 닿아도 됩니다.", "물기가 빠지는 처음 몇 시간은 온도를 천천히 올립니다."],
    facts: [fact("온도", "보통 800–900°C", true)],
    notes: ["초벌 온도는 흙과 유약에 따라 다릅니다. 쓰시는 흙의 안내를 따르세요."],
    scene: finished(dried, { tint: TINT.bisque }),
  });
  const kiln = object.firing ?? subject.firing;
  object.coats.forEach((coat, i) => {
    const flow = flowNote(coat, kiln, clay);
    add({
      key: `glaze${i + 1}`,
      title: `${coat.glaze.name} 입히기`,
      todo: [
        i ? "앞의 유약이 마르면 이어서 입힙니다." : "젖은 스펀지로 먼지를 닦고 말립니다.",
        "유약을 바닥까지 저어 농도를 맞춘 뒤 입힙니다.",
        ...(i === object.coats.length - 1 ? ["바닥에 닿는 면의 유약을 깨끗이 닦아 냅니다."] : []),
      ],
      facts: coatFacts(coat, object, clay),
      cautions: flow ? [flow] : [],
      scene: finished(dried, { tint: TINT.bisque, coats: object.coats.slice(0, i + 1).map((one, n) => ({ ...one, dripMm: 0, glaze: rawGlaze(n) })) }),
    });
  });
  add({
    key: "fire",
    title: object.coats.length ? "재벌하기" : "본소성하기",
    todo: [
      object.coats.length ? "기물끼리 닿지 않게 놓고, 바닥에 유약이 남지 않았는지 다시 봅니다." : "바닥이 고르게 앉는지 보고 가마에 놓습니다.",
      "콘을 함께 넣어 실제로 받은 열을 확인합니다.",
      "다 식은 뒤에 가마를 엽니다.",
    ],
    facts: [...firingFacts(kiln), fact("구운 크기", sizeText(inspection.finished), true)],
    scene: finished(1, { tint: undefined, coats: object.coats, firing: object.firing }),
  });
  return steps;
}

const spreadText = ([width, depth]: number[]) => `약 ${Math.round(width)} × ${Math.round(depth)} mm`;

/** 굽기 전의 유약은 어떤 색으로 구워지든 뿌연 가루다. */
const rawGlaze = (n: number) => ({ name: "", color: n % 2 ? "#d8d3cc" : "#f1eee8", gloss: 0, opacity: 1, breaking: 0, speckle: 0, crackle: 0 });

/** 처지기 쉬운 높이를 만드는 단계에서만 알린다. */
const droopWithin = (cautions: Caution[], from: number, to: number) =>
  cautions.filter(({ kind, atMm }) => kind === "droop" && (atMm ?? 0) >= from && (atMm ?? 0) < to).map(({ text }) => text);

interface Lift {
  from: number;
  to: number;
  /** 여기까지 쌓은 높이(완성 크기). 끝까지 쌓았으면 null. */
  cutMm: number | null;
  todo: string[];
}

/** 한 번에 쌓을 만큼씩 나눈 코일 줄. */
export function lifts(rows: CoilRowView[], smoothed: "none" | "inside" | "outside" | "both"): Lift[] {
  const count = Math.min(MAX_LIFTS, Math.ceil(rows.length / ROWS_AT_ONCE));
  const smooth = {
    none: "안팎의 줄이 보이게 두되, 줄 사이가 뜨지 않게 가볍게 눌러 붙입니다.",
    inside: "안쪽 줄은 위아래로 문질러 메우고, 바깥 줄은 그대로 둡니다.",
    outside: "바깥 줄은 위아래로 문질러 메우고, 안쪽 줄은 그대로 둡니다.",
    both: "안팎의 줄을 위아래로 문질러 메우고 고무칼로 고릅니다.",
  }[smoothed];
  return Array.from({ length: count }, (_, i) => {
    const from = Math.round((rows.length * i) / count) + 1;
    const to = Math.round((rows.length * (i + 1)) / count);
    const [a, b] = [rows[to - 1], rows[to]];
    return {
      from,
      to,
      cutMm: b ? a.center[1] + ((b.center[1] - a.center[1]) * a.diameterMm) / (a.diameterMm + b.diameterMm) : null,
      todo: [
        i ? "윗면을 다시 긁고 흙물을 바른 뒤 이어 쌓습니다." : "바닥 가장자리에 흙물을 바르고 첫 줄을 올립니다.",
        "줄마다 이음매를 비스듬히 잘라 맞대고, 이음매가 한곳에 몰리지 않게 자리를 옮깁니다.",
        smooth,
      ],
    };
  });
}

function workStep(work: Work, names: string[], { attached }: Making): Pick<Step, "key" | "title" | "todo" | "facts"> {
  const kinds: Record<Work, (typeof attached)[number]["type"][]> = { feet: ["ring", "legs"], spout: ["spout"], handle: ["handle"], other: ["other"], cut: ["hole", "other"], sculpt: [] };
  const facts = attached
    .filter((one) => kinds[work].includes(one.type) && (one.type !== "other" || one.cut === (work === "cut")))
    .map((one) => fact(one.count > 1 ? `${one.name} ×${one.count}` : one.name, attachedText(one)));
  const named = names.length === 1 ? names[0] : null;
  switch (work) {
    case "feet":
      return {
        key: "feet",
        title: `${named ?? "굽과 다리"} 붙이기`,
        todo: ["몸통이 뒤집어도 눌리지 않을 만큼 굳으면, 스펀지 위에 엎어 놓습니다.", JOIN, "바로 세워 수평을 보고, 뜨는 곳은 조금씩 깎아 맞춥니다."],
        facts,
      };
    case "spout":
      return {
        key: "spout",
        title: `${named ?? "물대"} 붙이기`,
        todo: ["물대를 만들어 몸통과 같은 굳기로 맞춥니다.", "몸통에 대고 자리를 그린 뒤, 물길을 먼저 뚫습니다.", JOIN],
        facts,
      };
    case "handle":
      return {
        key: "handle",
        title: `${named ?? "손잡이"} 붙이기`,
        todo: ["손잡이를 만들어 모양이 흐트러지지 않을 만큼 굳힙니다.", "붙을 두 자리를 몸통에 표시합니다.", JOIN, "이음매를 메운 뒤 비닐로 감싸 몸통과 물기를 맞춥니다."],
        facts,
      };
    case "other":
      return { key: "other", title: `${named ?? "나머지"} 붙이기`, todo: ["몸통과 같은 굳기로 맞춥니다.", JOIN], facts };
    case "cut":
      return {
        key: "cut-out",
        title: "구멍 내고 깎아 내기",
        todo: ["몸통이 가죽처럼 단단해지면 자리를 표시합니다.", "안쪽을 받치고 조금 작게 뚫은 뒤, 칼로 넓혀 맞춥니다.", "거스러미는 다 마르기 전에 스펀지로 닦습니다."],
        facts,
      };
    case "sculpt":
      return { key: "sculpt", title: "손으로 빚어 다듬기", todo: ["화면의 모습을 돌려 보며 누르고 당겨 모양을 맞춥니다.", "얇아진 곳은 흙을 덧대어 두께를 지킵니다."], facts };
  }
}
