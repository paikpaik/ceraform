import type { SceneObject } from "../../bridge/model";
import { takesFeet } from "../feet/feet";
import type { Caution } from "../inspector/cautions";
import { notYet } from "../making/steps";
import { hostFor, isSculpted } from "../objects/presets";
import { spotsOf } from "../texture/texture";

/** 이어서 할 만한 일. `say`는 Claude에게 할 말이고, `open`은 앱에서 바로 여는 것이다. */
export interface Step {
  label: string;
  say?: string;
  open?: "worksheet" | "making";
}

const MAX_STEPS = 3;
/** 한 번에 보일 유의사항. 많으면 무엇부터 할지 다시 헷갈린다. */
const MAX_CAUTIONS = 2;

/** 이야기하고 있는 기물. 여러 개를 골랐거나 무엇인지 알 수 없으면 null. */
export function subjectOf(objects: SceneObject[], selectedIds: string[]): SceneObject | null {
  if (selectedIds.length > 1) return null;
  return objects.find(({ id }) => id === selectedIds[0]) ?? (objects.length === 1 ? objects[0] : null);
}

/** 고칠 곳을 먼저, 그다음은 만드는 순서대로. */
export function nextSteps(object: SceneObject, objects: SceneObject[], cautions: Caution[]): { cautions: { text: string; label: string; say: string }[]; steps: Step[] } {
  const { name, generator, textures, touch, coats } = object;
  const about = (text: string) => `‘${name}’: ${text}`;
  const steps: Step[] = [];
  const host = hostFor(object, objects);
  if (host) steps.push({ label: `${host.name}에 붙이기`, say: `‘${name}’, ‘${host.name}’에 자연스럽게 이어지게 붙여줘` });
  else {
    if (takesFeet(generator)) steps.push({ label: "굽이나 다리 붙이기", say: about("어울리는 굽이나 다리를 붙여줘") });
    // 손으로 빚은 표면은 이미 손질한 것으로 본다.
    if (!textures.length && !touch && !isSculpted(generator) && spotsOf(generator).length) {
      steps.push({ label: "표면에 문양 넣기", say: about("표면에 어울리는 문양을 넣어줘") });
    }
    if (!coats.length) steps.push({ label: "유약 입히기", say: about("쓰임과 모양에 어울리는 유약을 골라 입혀줘") });
    steps.push({ label: "작업 지시서 만들기", open: "worksheet" });
    if (notYet(object) === null) steps.push({ label: "제작 가이드 보기", open: "making" });
  }
  return {
    cautions: cautions.slice(0, MAX_CAUTIONS).map(({ text, label, say }) => ({ text, label, say: about(say) })),
    steps: steps.slice(0, MAX_STEPS),
  };
}
