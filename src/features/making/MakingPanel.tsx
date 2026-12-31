import { useEffect, useMemo, useRef, useState } from "react";
import * as api from "../../bridge/commands";
import type { Clay, Firing, SceneObject, Seam, Size } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { inspectionCautions, shapeCautions } from "../inspector/cautions";
import { formingScale } from "../mold/mold";
import { foundation } from "../objects/presets";
import { checksShape } from "../sculpt/ShapeCheck";
import { mm } from "../worksheet/worksheet";
import type { Shown } from "../viewport/scene";
import { doneOf, rememberDone } from "./progress";
import { stepsOf, type Step, type Subject } from "./steps";

/** 단계에 맞춰 가운데 화면에 보일 것. */
export interface MakingScene {
  key: string;
  shown: Shown[];
  room?: Size;
}

interface MakingPanelProps {
  project: string;
  object: SceneObject;
  revision: number;
  clay: Clay;
  firing: Firing;
  seam: Seam;
  onScene(scene: MakingScene): void;
  onClose(): void;
}

async function subjectFor(object: SceneObject, clay: Clay, firing: Firing, seam: Seam): Promise<Subject> {
  const base = foundation(object.generator);
  const [making, shape, rows] = await Promise.all([
    api.getMaking(object.id, seam),
    checksShape(object.generator) ? api.checkShape(object.id) : null,
    base.type === "coil" ? api.coilView(base) : null,
  ]);
  return { object, making, clay, firing, rows, cautions: [...inspectionCautions(making.inspection), ...(shape ? shapeCautions(shape) : [])] };
}

/** 한 단계씩 따라 만드는 안내. 가운데 화면에는 그 단계까지 만든 모습이 보인다. */
export function MakingPanel({ project, object, revision, clay, firing, seam, onScene, onClose }: MakingPanelProps) {
  const piece = `${project}/${object.id}`;
  const [subject, setSubject] = useState<Subject | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [done, setDone] = useState(() => doneOf(piece));
  const [openKey, setOpenKey] = useState<string | null>(null);
  const list = useRef<HTMLOListElement>(null);

  useEffect(() => {
    let stale = false;
    subjectFor(object, clay, firing, seam).then(
      (next) => {
        if (stale) return;
        setSubject(next);
        setProblem(null);
      },
      (reason) => !stale && setProblem(String(reason)),
    );
    return () => {
      stale = true;
    };
  }, [revision]);

  const steps = useMemo(() => (subject ? stepsOf(subject) : []), [subject]);
  // 처음에는 아직 끝내지 않은 첫 단계를 편다.
  const found = steps.findIndex(({ key }) => key === openKey);
  const firstLeft = steps.findIndex(({ key }) => !done.includes(key));
  const at = found >= 0 ? found : Math.max(0, firstLeft);
  const step = steps[at] as Step | undefined;

  useEffect(() => {
    if (!step || !subject) return;
    const { width, depth, height } = subject.making.inspection.finished;
    const k = formingScale(clay);
    onScene({
      key: `making/${object.id}/${step.view === "table" ? step.key : "piece"}`,
      shown: step.scene,
      room: step.view === "table" ? undefined : { width: width * k, depth: depth * k, height: height * k },
    });
  }, [step]);
  useEffect(() => {
    list.current?.querySelector('[aria-expanded="true"]')?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const mark = (next: string[]) => {
    setDone(next);
    rememberDone(piece, next);
  };
  const go = (index: number) => steps[index] && setOpenKey(steps[index].key);
  const finish = () => {
    if (!step) return;
    if (!done.includes(step.key)) mark([...done, step.key]);
    if (at < steps.length - 1) go(at + 1);
  };
  const latest = useRef(go);
  latest.current = go;
  const here = useRef(at);
  here.current = at;
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey || document.querySelector("dialog[open]")) return;
      if (event.target instanceof HTMLElement && event.target.closest("input, select, textarea")) return;
      if (event.key === "ArrowRight") latest.current(here.current + 1);
      if (event.key === "ArrowLeft") latest.current(here.current - 1);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const count = steps.filter(({ key }) => done.includes(key)).length;
  const complete = steps.length > 0 && count === steps.length;
  return (
    <aside className="panel making" aria-label="제작 가이드">
      <header>
        <div>
          <h2>{object.name}</h2>
          <p>{steps.length ? (complete ? "모든 단계를 끝냈습니다" : `제작 가이드 · ${steps.length}단계 중 ${count}단계 끝냄`) : "제작 가이드"}</p>
        </div>
        <IconButton icon="close" label="제작 가이드 닫기" onClick={onClose} />
        <progress value={count} max={steps.length || 1} aria-label="끝낸 단계" />
      </header>
      {problem ? <p role="alert">{problem}</p> : !steps.length && <p className="hint">단계를 나누는 중입니다…</p>}
      <ol ref={list}>
        {steps.map((one, i) => (
          <li key={one.key} className={i === at ? "now" : undefined}>
            <input
              type="checkbox"
              aria-label={`${one.title} 끝냄`}
              checked={done.includes(one.key)}
              onChange={() => mark(done.includes(one.key) ? done.filter((key) => key !== one.key) : [...done, one.key])}
            />
            <button className="step-title" aria-expanded={i === at} onClick={() => go(i)}>
              <small>{i + 1}</small>
              {one.title}
            </button>
            {i === at && <StepBody step={one} />}
          </li>
        ))}
      </ol>
      {step && (
        <footer>
          <button disabled={at === 0} onClick={() => go(at - 1)}>
            이전
          </button>
          <button className="primary" disabled={at === steps.length - 1 && done.includes(step.key)} onClick={finish}>
            <Icon name="check" size={16} />
            {at === steps.length - 1 ? "완성했어요" : "끝내고 다음"}
          </button>
        </footer>
      )}
    </aside>
  );
}

function StepBody({ step: { todo, facts, pieces, coils, notes, cautions, until } }: { step: Step }) {
  return (
    <div className="step">
      <ul>
        {todo.map((text) => (
          <li key={text}>{text}</li>
        ))}
      </ul>
      {facts.length > 0 && (
        <dl>
          {facts.map(({ label, value, strong }) => (
            <div key={label} className={strong ? "strong" : undefined}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      )}
      {pieces && (
        <table>
          <thead>
            <tr>
              <th scope="col">조각</th>
              <th scope="col">장</th>
              <th scope="col">크기 (mm)</th>
            </tr>
          </thead>
          <tbody>
            {pieces.map(({ name, count, round, widthMm, heightMm }, i) => (
              <tr key={i}>
                <td>{name}</td>
                <td>{count}</td>
                <td>{round ? `지름 ${mm(widthMm)}` : `${mm(widthMm)} × ${mm(heightMm)}`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {coils && (
        <table>
          <thead>
            <tr>
              <th scope="col">줄</th>
              <th scope="col">길이 (mm)</th>
              <th scope="col">굵기</th>
            </tr>
          </thead>
          <tbody>
            {coils.lengthsMm.map((length, i) => (
              <tr key={i}>
                <td>{coils.from + i}</td>
                <td>{Math.round(length)}</td>
                <td>{mm(coils.diametersMm[i])}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {notes.length > 0 && (
        <div className="notes">
          {notes.map((text) => (
            <p key={text}>{text}</p>
          ))}
        </div>
      )}
      {cautions.map((text) => (
        <p role="alert" key={text}>
          {text}
        </p>
      ))}
      {until && <p className="until">{until}</p>}
    </div>
  );
}
