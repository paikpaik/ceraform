import type { ModelFormat } from "../../bridge/commands";
import type { Generator, Mold, MoldReport } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { bodyOf, DEFAULT_MOLD, type MoldView } from "./mold";

interface MoldPanelProps {
  generator: Generator;
  mold: Mold | null;
  report: MoldReport | null;
  problem: string | null;
  /** 기물을 보고 있으면 null. */
  view: MoldView | null;
  onView(view: MoldView | null): void;
  onChange(mold: Mold | null): void;
  onPreview(mold: Mold | null): void;
  onExport(format: ModelFormat): void;
}

const VIEWS = [
  { value: "vessel", label: "기물" },
  { value: "closed", label: "닫음" },
  { value: "open", label: "펼침" },
] as const;

const OUTSIDES = [
  { value: "block", label: "사각" },
  { value: "round", label: "원통" },
] as const;

const mm = (value: number) => value.toFixed(1);

/** 기물을 흙물로 떠낼 석고 몰드의 치수. */
export function MoldPanel({ generator, mold, report, problem, view, onView, onChange, onPreview, onExport }: MoldPanelProps) {
  if (!mold) {
    return (
      <>
        <button
          className="wide"
          onClick={() => {
            onChange(DEFAULT_MOLD);
            onView("open");
          }}
        >
          <Icon name="mold" size={16} />
          석고 몰드 만들기
        </button>
        <p className="hint">흙물을 부어 떠내는 분할 몰드입니다. 기물을 고치면 몰드도 따라 바뀝니다.</p>
      </>
    );
  }
  const field = (label: string, key: "plasterMm" | "keyMm" | "spareMm" | "spareDeg" | "draftDeg", min: number, max: number, unit = "mm") => {
    const bounded = (value: number): Mold => ({ ...mold, [key]: Math.min(max, Math.max(min, value)) });
    return (
      <NumberField
        key={key}
        label={label}
        unit={unit}
        min={min}
        step={1}
        value={mold[key]}
        onCommit={(value) => onChange(bounded(value))}
        onPreview={(value) => onPreview(value === null ? null : bounded(value))}
      />
    );
  };
  const body = bodyOf(generator);
  const footed = body.type === "wheel" && body.foot !== null;
  return (
    <>
      <Segmented<MoldView | "vessel">
        label="보기"
        value={view ?? "vessel"}
        options={VIEWS}
        onChange={(next) => onView(next === "vessel" ? null : next)}
      />
      <Segmented label="바깥 모양" value={mold.outside} options={OUTSIDES} onChange={(outside) => onChange({ ...mold, outside })} />
      {field("석고 두께", "plasterMm", 10, 300)}
      {field("정렬 키 지름", "keyMm", 3, 60)}
      {field("스페어 높이", "spareMm", 0, 200)}
      {mold.spareMm > 0 && field("스페어 벌어짐", "spareDeg", 0, 45, "°")}
      {footed ? (
        field("굽 안쪽 빼기 각도", "draftDeg", 0, 15, "°")
      ) : (
        <label className="check">
          <input
            type="checkbox"
            checked={mold.basePart}
            onChange={(event) => onChange({ ...mold, basePart: event.target.checked })}
          />
          바닥 파트 따로
        </label>
      )}
      {problem && <p role="alert">{problem}</p>}
      {report && !problem && <Facts report={report} attached={body !== generator} />}
      <div className="actions">
        {(["stl", "obj"] as const).map((format) => (
          <button key={format} disabled={!report?.sound || problem !== null} onClick={() => onExport(format)}>
            {format.toUpperCase()} 저장
          </button>
        ))}
        <button
          onClick={() => {
            onView(null);
            onChange(null);
          }}
        >
          몰드 없애기
        </button>
      </div>
    </>
  );
}

function Facts({ report, attached }: { report: MoldReport; attached: boolean }) {
  return (
    <div className="facts">
      {!report.sound && (
        <p role="alert">파트가 서로 맞물리지 않습니다. 석고 두께나 정렬 키 크기를 바꿔 주세요.</p>
      )}
      <table>
        <thead>
          <tr>
            <th scope="col">실제 크기 mm</th>
            <th scope="col">너비</th>
            <th scope="col">깊이</th>
            <th scope="col">높이</th>
          </tr>
        </thead>
        <tbody>
          {report.parts.map(({ name, size }) => (
            <tr key={name}>
              <th scope="row">{name}</th>
              <td>{mm(size.width)}</td>
              <td>{mm(size.depth)}</td>
              <td>{mm(size.height)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <dl>
        <div>
          <dt>가득 채울 흙물</dt>
          <dd>{Math.round(report.slipMl)} ml</dd>
        </div>
        <div>
          <dt>석고 부피</dt>
          <dd>{(report.plasterCm3 / 1000).toFixed(2)} L</dd>
        </div>
        {report.wallMm !== null && (
          <div>
            <dt>흙물이 붙을 두께</dt>
            <dd>{mm(report.wallMm)} mm</dd>
          </div>
        )}
      </dl>
      <p className="hint">
        {report.section.hasBase ? "바닥을 먼저 빼고 앞뒤를 벌립니다. " : ""}
        {attached ? "몸통만 뜹니다. 손잡이와 구멍은 떼어 낸 뒤 더합니다. " : ""}
        두께는 흙물을 두는 시간으로 맞추며, 몰드가 정해 주지 않습니다.
      </p>
    </div>
  );
}
