import { useEffect, useState } from "react";
import { checkShape, inspectObject } from "../../bridge/commands";
import type { SceneObject } from "../../bridge/model";
import { inspectionCautions, isThin, shapeCautions, type Caution } from "../inspector/cautions";
import { checksShape } from "../sculpt/ShapeCheck";
import { nextSteps } from "./next";

/** 손을 멈춘 뒤에 점검한다. */
const CHECK_AFTER_MS = 500;

async function cautionsFor({ id, generator }: SceneObject, minWallMm: number): Promise<Caution[]> {
  const [facts, shape] = await Promise.all([inspectObject(id), checksShape(generator) ? checkShape(id) : null]);
  const found = inspectionCautions(facts);
  if (!shape) return found;
  if (isThin(shape, minWallMm)) {
    found.push({
      text: `바닥에서 ${shape.thinnestHeightMm!.toFixed(0)} mm 높이의 벽이 ${shape.thinnestMm!.toFixed(1)} mm로 얇습니다. ${minWallMm} mm보다 두껍게 하는 편이 안전합니다.`,
      kind: "thin",
      label: "얇은 벽 두껍게 하기",
      say: `가장 얇은 벽이 ${minWallMm}mm보다 얇지 않게 두껍게 해줘`,
    });
  }
  return [...found, ...shapeCautions(shape)];
}

interface NextStepsProps {
  object: SceneObject;
  objects: SceneObject[];
  revision: number;
  minWallMm: number;
  /** 말할 수 없는 동안에는 없다. */
  onSay?(text: string): void;
  onOpen(what: "worksheet" | "making"): void;
  /** 점검이 끝나 높이가 바뀌었다. */
  onReady?(): void;
}

/** 지금 기물에서 살펴볼 곳과 이어서 할 만한 일. 점검이 끝나야 나와, 누르려는 단추가 밀리지 않는다. */
export function NextSteps({ object, objects, revision, minWallMm, onSay, onOpen, onReady }: NextStepsProps) {
  const [checked, setChecked] = useState<{ revision: number; cautions: Caution[] } | null>(null);
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      cautionsFor(object, minWallMm).then(
        (cautions) => !stale && setChecked({ revision, cautions }),
        () => {}, // 그 사이 바뀌거나 지워진 객체
      );
    }, CHECK_AFTER_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
    // 다른 객체로 바뀌면 key로 새로 시작하고, 고치면 revision이 바뀐다.
  }, [revision, minWallMm]);
  const ready = checked?.revision === revision;
  useEffect(() => {
    if (ready) onReady?.();
  }, [ready]);
  if (!ready) return null;

  const { cautions, steps } = nextSteps(object, objects, checked.cautions);
  return (
    <section className="next-steps" aria-label="다음에 할 일">
      {cautions.map(({ text, label, say }) => (
        <div className="caution" key={label}>
          <p role="alert">{text}</p>
          <button disabled={!onSay} title={say} onClick={() => onSay?.(say)}>
            {label}
          </button>
        </div>
      ))}
      <h3>다음에 할 일</h3>
      <ul className="examples">
        {steps.map(({ label, say, open }) => (
          <li key={label}>
            <button disabled={!open && !onSay} title={say} onClick={() => (open ? onOpen(open) : onSay?.(say!))}>
              {label}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
