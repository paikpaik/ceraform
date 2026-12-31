import type { Inspection, ShapeCheck } from "../../bridge/model";

/** 이보다 조금 기울어 넘어지면 알린다. 살짝 부딪히거나 고르지 않은 바닥에서도 위태로운 정도다. */
const UNSTEADY_DEG = 12;
/** 두꺼운 곳이 얇은 벽의 이 배를 넘으면 따로 말라 금이 가기 쉽다고 알린다. */
const UNEVEN = 3;

/** 만들거나 구울 때 문제가 될 곳. */
export interface Caution {
  kind: "void" | "spill" | "tip" | "droop" | "lumpy" | "cross" | "thin";
  text: string;
  /** 문제가 되는 높이. 바닥에서 잰 성형 크기. */
  atMm?: number;
  /** 고치는 일의 이름과, 대화로 고칠 때 할 말. */
  label: string;
  say: string;
}

export function inspectionCautions({ trappedVoids, spillsAtMm, tipsAtDeg }: Inspection): Caution[] {
  const found: Caution[] = [];
  if (trappedVoids > 0) {
    found.push({
      text: `막힌 빈 공간이 ${trappedVoids}곳 있습니다. 소성할 때 터질 수 있으니 공기구멍을 뚫어 주세요.`,
      kind: "void",
      label: "공기구멍 뚫기",
      say: "막힌 빈 공간에 눈에 띄지 않게 공기구멍을 뚫어줘",
    });
  }
  if (spillsAtMm !== null) {
    found.push({
      text: `입구보다 낮은 높이 ${Math.round(spillsAtMm)} mm에서 넘칩니다. 물대 끝이나 벽의 구멍 높이를 확인해 주세요.`,
      kind: "spill",
      label: "넘치지 않게 고치기",
      say: "입구보다 낮은 곳에서 넘치지 않게 고쳐줘",
    });
  }
  if (tipsAtDeg !== null && tipsAtDeg < UNSTEADY_DEG) {
    const how = tipsAtDeg < 1 ? "무게중심이 다리 밖에 있어 서지 못합니다." : `${Math.floor(tipsAtDeg)}°만 기울어도 넘어집니다.`;
    found.push({
      text: `${how} 다리를 바깥으로 옮기거나 벌리고, 두 개면 개수를 늘려 주세요.`,
      kind: "tip",
      label: "넘어지지 않게 고치기",
      say: "쉽게 넘어지지 않게 다리를 고쳐줘",
    });
  }
  return found;
}

export function isThin({ thinnestMm }: ShapeCheck, minWallMm: number): boolean {
  return thinnestMm !== null && thinnestMm < minWallMm - 0.1;
}

export function shapeCautions({ stand, selfIntersecting }: ShapeCheck): Caution[] {
  const found: Caution[] = [];
  const droop = stand?.droop && stand.droop.load > 1 ? stand.droop : null;
  if (droop) {
    found.push({
      text: `바닥에서 ${droop.heightMm.toFixed(0)} mm 높이의 ${droop.inward ? "어깨가 안으로" : "벽이 바깥으로"} ${droop.reachMm.toFixed(0)} mm 눕듯이 뻗어, 젖은 흙이면 처지기 쉽습니다. 꾸덕해질 때까지 받치거나 벽을 더 세워 주세요. 흙의 무르기에 따라 다른 어림입니다.`,
      kind: "droop",
      atMm: droop.heightMm,
      label: "처지지 않게 벽 세우기",
      say: "젖은 흙이 처지지 않을 만큼 벽을 더 세워줘",
    });
  }
  if (stand && stand.thickestMm > UNEVEN * stand.thinnestMm) {
    const times = (stand.thickestMm / stand.thinnestMm).toFixed(1);
    found.push({
      text: `바닥에서 ${stand.thickestHeightMm.toFixed(0)} mm 높이의 흙이 ${stand.thickestMm.toFixed(1)} mm로, 얇은 벽의 ${times}배입니다. 따로 말라 금이 가기 쉬우니 두께를 맞추거나 천천히 말려 주세요.`,
      kind: "lumpy",
      label: "두께 고르게 맞추기",
      say: "마르면서 금이 가지 않게 두께를 고르게 맞춰줘",
    });
  }
  if (selfIntersecting) {
    found.push({
      text: "표면이 서로 뚫고 지나가는 곳이 있습니다. 다듬기로 펴거나 실행 취소해 주세요.",
      kind: "cross",
      label: "겹친 표면 고치기",
      say: "표면이 서로 뚫고 지나가는 곳을 찾아 고쳐줘",
    });
  }
  return found;
}
