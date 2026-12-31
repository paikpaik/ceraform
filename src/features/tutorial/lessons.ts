import type { SceneObject } from "../../bridge/model";
import type { Place } from "../guide/places";
import { foundation } from "../objects/presets";

/** 단계를 끝냈는지 알아보는 데 쓰는 지금 상태. */
export interface Now {
  objects: SceneObject[];
  selectedIds: string[];
  /** 지금까지 화면을 돌려 본 횟수. */
  turns: number;
  /** 제작 가이드를 보고 있는지. */
  guided: boolean;
}

export interface Lesson {
  key: string;
  title: string;
  /** 지금 할 일 하나. */
  todo: string;
  tip?: string;
  /** 해냈을 때 무엇이 달라졌는지. */
  praise: string;
  /** 짚어 줄 곳의 CSS 선택자. */
  target: string;
  /** 짚은 곳의 어느 쪽에 말풍선을 둘지. */
  side: "right" | "left" | "above" | "inside";
  /** 오른쪽에서 펴 둘 묶음. */
  section?: Place;
  /** 이 단계에서 골라 두어야 할 것. */
  needs?: "piece" | "handle";
  /** 시작할 때 기물이 잘 보이는 쪽으로 화면을 되돌린다. */
  faces?: boolean;
  /** 끝낸 뒤에도 더 만져 볼 수 있게, 다음으로 넘어가기를 기다린다. */
  stays?: boolean;
  /** start는 이 단계를 시작할 때의 상태다. */
  done(now: Now, start: Now): boolean;
}

/** 함께 만드는 기물. */
export const pieceOf = ({ objects }: Now) => objects.find(({ generator }) => foundation(generator).type === "coil");
/** 아직 붙이지 않은 손잡이. */
export const handleOf = ({ objects }: Now) => objects.find(({ generator }) => generator.type === "sweep");

const joined = (now: Now) => {
  const generator = pieceOf(now)?.generator;
  return generator?.type === "boolean" && generator.parts.some((part) => part.generator.type === "sweep");
};
const shapeOf = (now: Now) => JSON.stringify(pieceOf(now)?.generator);

export const LESSONS: Lesson[] = [
  {
    key: "add",
    title: "기물 놓기",
    todo: "왼쪽에서 ‘코일’을 누르세요.",
    tip: "흙을 길게 밀어 한 줄씩 쌓아 만드는 기물입니다.",
    praise: "작업대에 기물이 놓였습니다.",
    target: '[data-tour="coil"]',
    side: "right",
    done: (now) => pieceOf(now) !== undefined,
  },
  {
    key: "turn",
    title: "돌려 보기",
    todo: "기물 옆 빈 곳을 누른 채 끌어 보세요.",
    tip: "스크롤하면 가까워지고 멀어집니다. F를 누르면 다시 화면에 맞춰집니다.",
    praise: "어느 쪽에서든 살펴볼 수 있습니다.",
    target: ".viewport .canvas",
    side: "inside",
    done: (now, start) => now.turns > start.turns,
  },
  {
    key: "shape",
    title: "모양 바꾸기",
    todo: "아래 도면의 선 위에 있는 동그란 점을 옆으로 끌어 보세요.",
    tip: "바깥으로 끌면 배가 부르고, 안으로 끌면 잘록해집니다.",
    praise: "쌓을 코일도 새 모양에 맞춰졌습니다. 더 끌어 보고, 되돌리려면 ⌘Z를 누르세요.",
    target: ".profile svg:not(.icon)",
    side: "above",
    needs: "piece",
    stays: true,
    done: (now, start) => shapeOf(now) !== shapeOf(start),
  },
  {
    key: "handle",
    title: "손잡이 만들기",
    todo: "왼쪽에서 ‘손잡이’를 누르세요.",
    tip: "고른 기물의 벽과 높이에 맞춰 만들어집니다.",
    praise: "벽에 맞춘 손잡이가 생겼습니다.",
    target: '[data-tour="sweep"]',
    side: "right",
    needs: "piece",
    done: (now) => handleOf(now) !== undefined || joined(now),
  },
  {
    key: "attach",
    title: "손잡이 붙이기",
    todo: "오른쪽 위의 파란 ‘붙이기’ 단추를 누르세요.",
    tip: "붙이기 전에는 따로 옮기거나 모양을 바꿀 수 있습니다.",
    praise: "몸통과 한 덩어리가 됐습니다. 붙인 뒤에도 ‘파트’에서 고칠 수 있습니다.",
    target: '[data-tour="attach"]',
    side: "left",
    needs: "handle",
    // 돌려 본 뒤라 새 손잡이가 기물 뒤에 가려 있을 수 있다.
    faces: true,
    done: joined,
  },
  {
    key: "glaze",
    title: "유약 입히기",
    todo: "마음에 드는 유약을 하나 누르세요.",
    praise: "다른 유약도 눌러 견줘 보세요. 색은 배합과 소성으로 짐작한 것이라 실제로는 시편을 구워 확인해야 합니다.",
    target: ".glazes",
    side: "left",
    section: "유약",
    needs: "piece",
    stays: true,
    done: (now) => (pieceOf(now)?.coats.length ?? 0) > 0,
  },
  {
    key: "size",
    title: "빚을 크기 보기",
    todo: "표에서 ‘성형’ 줄을 보세요. 흙으로 빚을 크기입니다.",
    praise: "마르고 구워지며 줄어드는 만큼 크게 잡은 값입니다. ‘완성’이 구운 뒤의 크기이고, 조심할 곳이 있으면 빨간 글씨로 알려 줍니다.",
    target: ".facts",
    side: "left",
    section: "제작 치수",
    needs: "piece",
    stays: true,
    // 읽기만 하는 단계다.
    done: () => true,
  },
  {
    key: "making",
    title: "제작 가이드 열기",
    todo: "‘제작 가이드 보기’를 누르세요.",
    tip: "흙 준비부터 가마까지, 이 기물을 빚는 순서가 나옵니다.",
    praise: "이 기물을 빚는 순서입니다.",
    target: '[data-tour="making"]',
    side: "left",
    section: "제작 치수",
    needs: "piece",
    done: (now) => now.guided,
  },
];

const indexOf = (key: string) => LESSONS.findIndex((lesson) => lesson.key === key);

/** 만들던 것이 지워졌으면 그것을 만드는 단계로 돌아간다. */
export function stepBack(at: number, now: Now): number {
  if (at > 0 && !pieceOf(now)) return 0;
  if (at === indexOf("attach") && !handleOf(now) && !joined(now)) return indexOf("handle");
  return at;
}

/** 이 단계를 하려면 먼저 골라야 할 객체. 이미 골라 두었으면 null. */
export function toChoose({ needs }: Lesson, now: Now): SceneObject | null {
  const object = needs && (needs === "piece" ? pieceOf(now) : handleOf(now));
  return !object || (now.selectedIds.length === 1 && now.selectedIds[0] === object.id) ? null : object;
}

const KEY = "ceraform.tutorial";
export const hasFinished = () => localStorage.getItem(KEY) === "done";
export const rememberFinished = () => localStorage.setItem(KEY, "done");
