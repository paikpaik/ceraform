import { useEffect, useState } from "react";
import { listPieces } from "../../bridge/commands";
import type {
  Generator,
  PieceSummary,
  Seam,
  TemplateFormat,
  TemplateOptions,
} from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { isBent } from "../tray/tray";

interface TemplatePanelProps {
  id: string;
  revision: number;
  generator: Generator;
  options: TemplateOptions;
  onChange(options: TemplateOptions): void;
  onExport(format: TemplateFormat): void;
}

const SEAMS: Record<Seam["type"], Seam> = {
  miter: { type: "miter" },
  butt: { type: "butt" },
  overlap: { type: "overlap", widthMm: 10 },
};

const JOINTS: { value: Seam["type"]; label: string }[] = [
  { value: "miter", label: "사선 45°" },
  { value: "butt", label: "맞댐" },
  { value: "overlap", label: "겹침" },
];

/** 판으로 만드는 형상을 자르기 위한 1:1 도안. */
export function TemplatePanel({ id, revision, generator, options, onChange, onExport }: TemplatePanelProps) {
  const shape = generator.type;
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
  // 각진 판 기물의 모서리는 면 수에 맞춘 각도로만 자른다.
  const around = generator.type === "tray" || (generator.type === "feet" && generator.form.type === "ring") ? generator.plan : null;
  const hasSeam = shape === "cylinder" || shape === "box" || (around ? isBent(around) : false);
  return (
    <div className="template">
      <h3>재단 템플릿 (1:1)</h3>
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
          <Segmented
            label={shape === "box" ? "모서리" : "이음매"}
            value={seam.type}
            options={shape === "box" ? JOINTS.slice(0, 2) : JOINTS}
            onChange={(type) => onChange({ ...options, seam: SEAMS[type] })}
          />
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
      <h3>단면 도안 (1:1)</h3>
      <p className="hint">치수를 적은 단면과, 물레질하면서 대어 볼 바깥 형판을 함께 저장합니다.</p>
      <OutputChoice {...props} />
    </div>
  );
}

type OutputChoiceProps = Pick<TemplatePanelProps, "options" | "onChange" | "onExport">;

const BASES = [
  { value: "forming", label: "성형 크기" },
  { value: "finished", label: "완성 크기" },
] as const;
const PAPERS = [
  { value: "a4", label: "A4" },
  { value: "a3", label: "A3" },
] as const;

function OutputChoice({ options, onChange, onExport }: OutputChoiceProps) {
  return (
    <>
      <Segmented label="치수 기준" value={options.basis} options={BASES} onChange={(basis) => onChange({ ...options, basis })} />
      <Segmented label="PDF 용지" value={options.paper} options={PAPERS} onChange={(paper) => onChange({ ...options, paper })} />
      <div className="actions">
        <button onClick={() => onExport("pdf")}>PDF 저장</button>
        <button onClick={() => onExport("svg")}>SVG 저장</button>
      </div>
    </>
  );
}
