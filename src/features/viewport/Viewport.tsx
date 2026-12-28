import { useEffect, useRef, useState } from "react";
import { generateMesh } from "../../bridge/commands";
import type { SceneObject } from "../../bridge/model";
import { createScene, type GizmoMode, type SceneEvents, type ViewportScene } from "./scene";

interface ViewportProps extends SceneEvents {
  /** 미리보기 중인 형상이 반영된 목록. */
  objects: SceneObject[];
  selectedId: string | null;
  /** 형상을 만들지 못한 이유. 모두 성공하면 null. */
  onShapeError(message: string | null): void;
}

export function Viewport(props: ViewportProps) {
  const { objects, selectedId, onSelect, onTransform, onShapeError } = props;
  const container = useRef<HTMLDivElement>(null);
  const scene = useRef<ViewportScene | null>(null);
  const requested = useRef(new Map<string, string>());
  const events = useRef<SceneEvents>({ onSelect, onTransform });
  events.current = { onSelect, onTransform };
  const [mode, setMode] = useState<GizmoMode>("translate");

  useEffect(() => {
    const created = createScene(container.current!, {
      onSelect: (id) => events.current.onSelect(id),
      onTransform: (id, transform) => events.current.onTransform(id, transform),
    });
    scene.current = created;
    requested.current.clear();
    return () => {
      scene.current = null;
      created.dispose();
    };
  }, []);

  useEffect(() => {
    scene.current!.sync(objects, selectedId);
    const wanted = requested.current;
    for (const id of wanted.keys()) {
      if (!objects.some((object) => object.id === id)) wanted.delete(id);
    }
    for (const { id, generator } of objects) {
      const key = JSON.stringify(generator);
      if (wanted.get(id) === key) continue;
      wanted.set(id, key);
      // 늦게 도착한 이전 형상은 버리고, 실패하면 마지막으로 유효했던 형상을 남긴다.
      const current = () => wanted.get(id) === key;
      generateMesh(generator).then(
        (mesh) => {
          if (!current()) return;
          scene.current?.setGeometry(id, mesh);
          onShapeError(null);
        },
        (reason) => current() && onShapeError(String(reason)),
      );
    }
  }, [objects, selectedId, onShapeError]);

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
