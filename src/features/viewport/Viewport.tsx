import { useEffect, useRef, useState } from "react";
import { generateMesh } from "../../bridge/commands";
import type { Brush, SceneObject } from "../../bridge/model";
import { createScene, type GizmoMode, type PierceTarget, type SceneEvents, type ViewportScene } from "./scene";

/** 한 객체의 형상 계산. 형상은 JSON으로 비교한다. */
interface ShapeJob {
  wanted: string;
  done: string;
  busy: boolean;
  /** 조각한 획을 문서에 남기는 중. */
  saving: boolean;
}

interface ViewportProps extends Pick<SceneEvents, "onSelect" | "onTransform" | "onPierce"> {
  /** 미리보기 중인 형상이 반영된 목록. */
  objects: SceneObject[];
  selectedIds: string[];
  /** 조각할 객체와 브러시. */
  sculpt: { id: string; brush: Brush } | null;
  /** 구멍을 낼 객체와 구멍 크기. */
  pierce: PierceTarget | null;
  /** 획을 문서에 남긴다. 거부되면 false. */
  onStrokeEnd(): Promise<boolean>;
  onError(message: string): void;
  /** 형상을 만들지 못한 이유. 모두 성공하면 null. */
  onShapeError(message: string | null): void;
}

export function Viewport(props: ViewportProps) {
  const { objects, selectedIds, sculpt, pierce, onSelect, onTransform, onPierce, onStrokeEnd, onError, onShapeError } = props;
  const container = useRef<HTMLDivElement>(null);
  const scene = useRef<ViewportScene | null>(null);
  const shapes = useRef(new Map<string, ShapeJob>());
  const [redraw, setRedraw] = useState(0);
  const events = useRef<SceneEvents>(null!);
  events.current = {
    onSelect,
    onTransform,
    onPierce,
    canSculpt: (id) => {
      const job = shapes.current.get(id);
      return job !== undefined && !job.busy && !job.saving && job.done === job.wanted;
    },
    onStrokeEnd: async (id) => {
      const job = shapes.current.get(id);
      if (!job) return;
      job.saving = true;
      const saved = await onStrokeEnd();
      job.saving = false;
      if (saved) return;
      // 화면에만 남은 자국을 지우고 문서의 형상으로 되돌린다.
      job.done = "";
      setRedraw((n) => n + 1);
    },
    onSculptError: (reason) => onError(String(reason)),
  };
  const [mode, setMode] = useState<GizmoMode>("translate");

  useEffect(() => {
    const created = createScene(container.current!, {
      onSelect: (id, additive) => events.current.onSelect(id, additive),
      onTransform: (id, transform) => events.current.onTransform(id, transform),
      onPierce: (id, point, normal) => events.current.onPierce(id, point, normal),
      canSculpt: (id) => events.current.canSculpt(id),
      onStrokeEnd: (id) => events.current.onStrokeEnd(id),
      onSculptError: (reason) => events.current.onSculptError(reason),
    });
    scene.current = created;
    shapes.current.clear();
    return () => {
      scene.current = null;
      created.dispose();
    };
  }, []);

  // 선택보다 먼저 알려야 조각하는 동안 이동 손잡이가 붙지 않는다.
  useEffect(() => scene.current!.setSculpt(sculpt), [sculpt]);
  useEffect(() => scene.current!.setPierce(pierce), [pierce]);

  useEffect(() => {
    scene.current!.sync(objects, selectedIds);
    const jobs = shapes.current;
    for (const id of jobs.keys()) {
      if (!objects.some((object) => object.id === id)) jobs.delete(id);
    }
    // 객체마다 한 번에 하나씩만 계산한다. 계산하는 동안 바뀐 형상은 마지막 것만 이어서 만든다.
    const pump = async (id: string, job: ShapeJob) => {
      job.busy = true;
      while (jobs.get(id) === job && job.done !== job.wanted) {
        const wanted = job.wanted;
        try {
          const mesh = await generateMesh(JSON.parse(wanted));
          if (jobs.get(id) !== job) return;
          scene.current?.setGeometry(id, mesh);
          onShapeError(null);
        } catch (reason) {
          // 실패하면 마지막으로 유효했던 형상을 남긴다.
          if (jobs.get(id) === job && job.wanted === wanted) onShapeError(String(reason));
        }
        job.done = wanted;
      }
      job.busy = false;
    };
    for (const { id, generator } of objects) {
      const job = jobs.get(id) ?? { wanted: "", done: "", busy: false, saving: false };
      jobs.set(id, job);
      job.wanted = JSON.stringify(generator);
      if (!job.busy) void pump(id, job);
    }
  }, [objects, selectedIds, sculpt, pierce, redraw, onShapeError]);

  const choose = (next: GizmoMode) => {
    setMode(next);
    scene.current?.setGizmo(next);
  };
  return (
    <div className="viewport">
      <div ref={container} className="canvas" />
      <div className="viewport-tools">
        {!sculpt && !pierce && (
          <>
            <button aria-pressed={mode === "translate"} onClick={() => choose("translate")}>
              이동
            </button>
            <button aria-pressed={mode === "rotate"} onClick={() => choose("rotate")}>
              회전
            </button>
          </>
        )}
        <button onClick={() => scene.current?.fit()}>화면 맞춤</button>
      </div>
    </div>
  );
}
