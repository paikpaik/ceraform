import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as api from "../bridge/commands";
import type { Basis, Generator, Point, SceneObject, TemplateFormat, TemplateOptions } from "../bridge/model";
import { TextField } from "../components/TextField";
import { ClayPanel } from "../features/inspector/ClayPanel";
import { Measurements } from "../features/inspector/Measurements";
import { PlacementFields } from "../features/inspector/PlacementFields";
import { TemplatePanel } from "../features/template/TemplatePanel";
import { ShapeFields } from "../features/inspector/ShapeFields";
import { ObjectPanel } from "../features/objects/ObjectPanel";
import { createShape, type ShapeKind } from "../features/objects/presets";
import { ProfileEditor } from "../features/profile/ProfileEditor";
import { Viewport } from "../features/viewport/Viewport";
import { Toolbar } from "./Toolbar";
import { useDocument } from "./useDocument";

export type Action = "new" | "open" | "save" | "saveAs" | "undo" | "redo";

const NO_OBJECTS: SceneObject[] = [];

const isTyping = (target: EventTarget | null) =>
  target instanceof HTMLElement && target.closest("input, select, textarea") !== null;

export function App() {
  const { document: doc, error, setError, run, edit, load } = useDocument();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [preview, setPreview] = useState<{ id: string; generator: Generator } | null>(null);
  const [shapeError, setShapeError] = useState<string | null>(null);
  const [template, setTemplate] = useState<TemplateOptions>({
    basis: "forming",
    seam: { type: "miter" },
    paper: "a4",
  });
  const [notice, setNotice] = useState<string | null>(null);

  const objects = doc?.project.objects ?? NO_OBJECTS;
  const selected = objects.find((object) => object.id === selectedId) ?? null;
  const shown = useMemo(
    () =>
      preview
        ? objects.map((o) => (o.id === preview.id ? { ...o, generator: preview.generator } : o))
        : objects,
    [objects, preview],
  );

  const act = useCallback(
    async (action: Action) => {
      // 입력 중이던 값을 먼저 확정한다. 확정된 편집은 아래 요청보다 앞에 줄을 선다.
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      setNotice(null);
      switch (action) {
        case "new":
        case "open":
          if (await load(action === "new" ? api.newProject : api.openProject)) setSelectedId(null);
          break;
        case "save":
        case "saveAs":
          await load(() => api.saveProject(action === "saveAs"));
          break;
        case "undo":
          await load(api.undo);
          break;
        case "redo":
          await load(api.redo);
          break;
      }
    },
    [load],
  );

  useEffect(() => {
    const unlisten = listen<Action>("menu", ({ payload }) => void act(payload));
    return () => void unlisten.then((stop) => stop());
  }, [act]);

  const replace = async (object: SceneObject) => {
    await edit({ type: "replaceObject", object });
    // 거부되면 미리보기를 걷어내 마지막 정상 모델로 돌아간다.
    setPreview(null);
  };
  const select = async (request: Promise<string | null | undefined>) => {
    const id = await request;
    if (id) setSelectedId(id);
  };
  const remove = useCallback((id: string) => void edit({ type: "deleteObject", id }), [edit]);

  const removeSelected = useRef<() => void>(() => {});
  removeSelected.current = () => selected && remove(selected.id);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.key === "Delete" || event.key === "Backspace") && !isTyping(event.target)) {
        removeSelected.current();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const exportStl = async (scope: "selected" | "all", basis: Basis) => {
    setNotice(null);
    const targets = scope === "all" ? objects : selected ? [selected] : [];
    const files = await run(() => api.exportStl(targets.map((o) => o.id), basis));
    if (files?.length) {
      const label = basis === "finished" ? "완성" : "성형";
      setNotice(`STL ${files.length}개를 저장했습니다 (단위 mm, ${label} 크기)`);
    }
  };

  const exportTemplate = async (id: string, format: TemplateFormat) => {
    setNotice(null);
    if (await run(() => api.exportTemplate(id, format, template))) {
      setNotice("재단 템플릿을 저장했습니다. 인쇄할 때 배율을 100%(실제 크기)로 맞춰 주세요");
    }
  };

  if (!doc) return <p role="alert">{error}</p>;

  const generator = selected?.generator;
  const profile =
    generator?.type === "extrusion"
      ? { kind: "outline" as const, points: generator.outline, with: (outline: Point[]) => ({ ...generator, outline }) }
      : generator?.type === "sweep" || generator?.type === "coil"
        ? { kind: generator.type === "coil" ? ("wall" as const) : ("path" as const), points: generator.path, with: (path: Point[]) => ({ ...generator, path }) }
        : null;
  const previewShape = (next: Generator | null) =>
    setPreview(next && selected ? { id: selected.id, generator: next } : null);
  const message = error ?? shapeError;

  return (
    <div className="layout">
      <Toolbar
        document={doc}
        hasSelection={selected !== null}
        onAction={(action) => void act(action)}
        onRename={(name) => void edit({ type: "renameProject", name })}
        onExport={(scope, basis) => void exportStl(scope, basis)}
      />
      <ObjectPanel
        objects={objects}
        selectedId={selectedId}
        onSelect={setSelectedId}
        onAdd={(kind: ShapeKind) => void select(edit({ type: "addObject", ...createShape(kind, objects, selected) }))}
        onDuplicate={(id) => void select(edit({ type: "duplicateObject", id }))}
        onDelete={remove}
      />
      <main>
        <Viewport
          objects={shown}
          selectedId={selectedId}
          onSelect={setSelectedId}
          onTransform={(id, transform) => {
            const object = objects.find((o) => o.id === id);
            if (object) void replace({ ...object, transform });
          }}
          onShapeError={setShapeError}
        />
        {selected && profile && (
          <ProfileEditor
            key={selected.id}
            kind={profile.kind}
            points={profile.points}
            onPreview={(points) => previewShape(points && profile.with(points))}
            onCommit={(points) => void replace({ ...selected, generator: profile.with(points) })}
          />
        )}
      </main>
      <aside className="panel inspector">
        {selected ? (
          <section key={selected.id}>
            <h2>속성 (완성 크기)</h2>
            <TextField
              label="이름"
              value={selected.name}
              onCommit={(name) => void replace({ ...selected, name })}
            />
            <ShapeFields
              generator={selected.generator}
              onPreview={previewShape}
              onCommit={(next) => void replace({ ...selected, generator: next })}
            />
            <PlacementFields
              transform={selected.transform}
              onCommit={(transform) => void replace({ ...selected, transform })}
            />
            <h2>치수 확인</h2>
            <Measurements id={selected.id} revision={doc.revision} />
            <TemplatePanel
              id={selected.id}
              revision={doc.revision}
              shape={selected.generator.type}
              options={template}
              onChange={setTemplate}
              onExport={(format) => void exportTemplate(selected.id, format)}
            />
          </section>
        ) : (
          <p className="hint">객체를 선택하면 치수를 바꿀 수 있습니다.</p>
        )}
        <ClayPanel
          clay={doc.project.clay}
          onChange={(clay) => void edit({ type: "setClay", clay })}
          onError={setError}
        />
      </aside>
      <footer className="status">
        <span>단위: mm</span>
        <span>{selected ? `선택: ${selected.name}` : "선택 없음"}</span>
        {message ? <span role="alert">{message}</span> : notice && <span role="status">{notice}</span>}
      </footer>
    </div>
  );
}
