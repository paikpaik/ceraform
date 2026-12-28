import { useEffect, useState } from "react";
import { listPieces } from "../../bridge/commands";
import type {
  Basis,
  Generator,
  Paper,
  PieceSummary,
  Seam,
  TemplateFormat,
  TemplateOptions,
} from "../../bridge/model";
import { NumberField } from "../../components/NumberField";

interface TemplatePanelProps {
  id: string;
  revision: number;
  shape: Generator["type"];
  options: TemplateOptions;
  onChange(options: TemplateOptions): void;
  onExport(format: TemplateFormat): void;
}

const SEAMS: Record<Seam["type"], Seam> = {
  miter: { type: "miter" },
  butt: { type: "butt" },
  overlap: { type: "overlap", widthMm: 10 },
};

/** 판으로 만드는 형상을 자르기 위한 1:1 도안. */
export function TemplatePanel({ id, revision, shape, options, onChange, onExport }: TemplatePanelProps) {
  const [result, setResult] = useState<{ pieces: PieceSummary[] } | { reason: string } | null>(null);

  // 상자 모서리는 겹칠 수 없으므로 겹침을 고른 상태라면 맞댐으로 다룬다.
  const seam: Seam =
    shape === "box" && options.seam.type === "overlap" ? { type: "butt" } : options.seam;

  useEffect(() => {
    let stale = false;
    listPieces(id, options).then(
      (pieces) => !stale && setResult({ pieces }),
      (reason) => !stale && setResult({ reason: String(reason) }),
    );
    return () => {
      stale = true;
    };
  }, [id, revision, options]);

  if (!result) return null;
  const failed = "reason" in result;
  const hasSeam = shape === "cylinder" || shape === "box";
  return (
    <div className="template">
      <h2>재단 템플릿 (1:1)</h2>
      {failed ? (
        <p className="hint">{result.reason}</p>
      ) : (
        <ul>
          {result.pieces.map((piece) => (
            <li key={piece.name}>
              <strong>{piece.name}</strong> {piece.count}장 ·{" "}
              {piece.round
                ? `지름 ${piece.widthMm.toFixed(1)}`
                : `${piece.widthMm.toFixed(1)} × ${piece.heightMm.toFixed(1)}`}{" "}
              mm · 두께 {piece.thicknessMm.toFixed(1)}
              {piece.note && <div className="hint">{piece.note}</div>}
            </li>
          ))}
        </ul>
      )}
      {hasSeam && !(failed && seam.type !== "overlap") && (
        <>
          <label className="field">
            <span>{shape === "box" ? "모서리" : "이음매"}</span>
            <select
              value={seam.type}
              onChange={(event) =>
                onChange({ ...options, seam: SEAMS[event.target.value as Seam["type"]] })
              }
            >
              <option value="miter">사선 45°</option>
              <option value="butt">맞댐</option>
              {shape === "cylinder" && <option value="overlap">겹침</option>}
            </select>
          </label>
          {seam.type === "overlap" && (
            <NumberField
              label="겹침 폭 (판에서 잰 값)"
              min={0.1}
              value={seam.widthMm}
              onCommit={(widthMm) => onChange({ ...options, seam: { type: "overlap", widthMm } })}
            />
          )}
        </>
      )}
      {!failed && <OutputChoice options={options} onChange={onChange} onExport={onExport} />}
    </div>
  );
}

/** 물레 기물의 1:1 단면 도안. 치수는 도안에 함께 적힌다. */
export function SectionPanel(props: OutputChoiceProps) {
  return (
    <div className="template">
      <h2>단면 도안 (1:1)</h2>
      <p className="hint">치수를 적은 단면과, 물레질하면서 대어 볼 바깥 형판을 함께 저장합니다.</p>
      <OutputChoice {...props} />
    </div>
  );
}

type OutputChoiceProps = Pick<TemplatePanelProps, "options" | "onChange" | "onExport">;

function OutputChoice({ options, onChange, onExport }: OutputChoiceProps) {
  return (
    <div className="grid-2">
      <select
        aria-label="템플릿 치수 기준"
        value={options.basis}
        onChange={(event) => onChange({ ...options, basis: event.target.value as Basis })}
      >
        <option value="forming">성형 크기</option>
        <option value="finished">완성 크기</option>
      </select>
      <select
        aria-label="PDF 용지"
        value={options.paper}
        onChange={(event) => onChange({ ...options, paper: event.target.value as Paper })}
      >
        <option value="a4">A4 용지</option>
        <option value="a3">A3 용지</option>
      </select>
      <button onClick={() => onExport("pdf")}>PDF 저장</button>
      <button onClick={() => onExport("svg")}>SVG 저장</button>
    </div>
  );
}
