import { useEffect, useState } from "react";
import { generateCylinder, type MeshData } from "../bridge/mesh";
import { Viewport } from "../features/viewport/Viewport";

export function App() {
  const [radius, setRadius] = useState(40);
  const [height, setHeight] = useState(90);
  const [mesh, setMesh] = useState<MeshData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    generateCylinder({ radius, height, radialSegments: 128, verticalSegments: 1 }).then(
      (next) => {
        if (stale) return;
        setMesh(next);
        setError(null);
      },
      (reason) => {
        // 실패하면 마지막으로 유효했던 모델을 화면에 남긴다.
        if (!stale) setError(String(reason));
      },
    );
    return () => {
      stale = true;
    };
  }, [radius, height]);

  return (
    <div className="layout">
      <Viewport mesh={mesh} />
      <aside className="panel">
        <h1>원통</h1>
        <NumberField label="반지름" value={radius} onChange={setRadius} />
        <NumberField label="높이" value={height} onChange={setHeight} />
        {error && <p role="alert">{error}</p>}
      </aside>
      <footer className="status">
        단위: mm | 삼각형 {mesh ? (mesh.indices.length / 3).toLocaleString() : "-"}개
      </footer>
    </div>
  );
}

interface NumberFieldProps {
  label: string;
  value: number;
  onChange(value: number): void;
}

function NumberField({ label, value, onChange }: NumberFieldProps) {
  const [text, setText] = useState(String(value));
  return (
    <label>
      {label} (mm)
      <input
        type="number"
        min={0.1}
        step={0.1}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          const next = event.target.valueAsNumber;
          if (Number.isFinite(next)) onChange(next);
        }}
      />
    </label>
  );
}
