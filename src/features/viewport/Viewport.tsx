import { useEffect, useRef, useState } from "react";
import { generateMesh } from "../../bridge/commands";
import type { SceneObject } from "../../bridge/model";
import { createScene, type GizmoMode, type SceneEvents, type ViewportScene } from "./scene";

/** 한 객체의 형상 계산. 형상은 JSON으로 비교한다. */
interface ShapeJob {
  wanted: string;
  done: string;
  busy: boolean;
}

interface ViewportProps extends SceneEvents {
  /** 미리보기 중인 형상이 반영된 목록. */
  objects: SceneObject[];
  selectedIds: string[];
  /** 형상을 만들지 못한 이유. 모두 성공하면 null. */
  onShapeError(message: string | null): void;
}

export function Viewport(props: ViewportProps) {
  const { objects, selectedIds, onSelect, onTransform, onShapeError } = props;
  const container = useRef<HTMLDivElement>(null);
  const scene = useRef<ViewportScene | null>(null);
  const shapes = useRef(new Map<string, ShapeJob>());
  const events = useRef<SceneEvents>({ onSelect, onTransform });
  events.current = { onSelect, onTransform };
  const [mode, setMode] = useState<GizmoMode>("translate");

  useEffect(() => {
    const created = createScene(container.current!, {
      onSelect: (id, additive) => events.current.onSelect(id, additive),
      onTransform: (id, transform) => events.current.onTransform(id, transform),
    });
    scene.current = created;
    shapes.current.clear();
    return () => {
      scene.current = null;
      created.dispose();
    };
  }, []);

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
      const job = jobs.get(id) ?? { wanted: "", done: "", busy: false };
      jobs.set(id, job);
      job.wanted = JSON.stringify(generator);
      if (!job.busy) void pump(id, job);
    }
  }, [objects, selectedIds, onShapeError]);

  const choose = (next: GizmoMode) => {
    setMode(next);
    scene.current?.setGizmo(next);
  };
  return (
    <div className="viewport">
      <div ref={container} className="canvas" />
      <div className="viewport-tools">
        <button aria-pressed={mode === "translate"} onClick={() => choose("translate")}>
          이동
        </button>
        <button aria-pressed={mode === "rotate"} onClick={() => choose("rotate")}>
          회전
        </button>
        <button onClick={() => scene.current?.fit()}>화면 맞춤</button>
      </div>
    </div>
  );
}
