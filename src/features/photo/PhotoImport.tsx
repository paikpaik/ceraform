import { useEffect, useRef, useState, type PointerEvent } from "react";
import { keepPhoto, loadPhoto, tracePhoto } from "../../bridge/commands";
import type { KnownSize, Matrix, PhotoDraft, PhotoOptions, Wheel } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { smoothPath } from "../profile/curve";
import type { LoadedPhoto } from "./image";

interface PhotoImportProps {
  photo: LoadedPhoto;
  onCreate(name: string, wheel: Wheel): void;
  onCancel(): void;
}

const KNOWN = [
  { value: "height", label: "높이" },
  { value: "rim", label: "입구 지름" },
  { value: "widest", label: "최대 지름" },
] as const;

type Crop = NonNullable<PhotoOptions["crop"]>;

/** 치수를 사진 위에 그리기 위한 역행렬. */
function inverse([a, b, c, d, e, f]: Matrix): string {
  const k = 1 / (a * d - b * c);
  return `matrix(${[d * k, -b * k, -c * k, a * k, (c * f - d * e) * k, (b * e - a * f) * k].join(" ")})`;
}

/** 사진에서 찾은 윤곽을 확인하고 실제 치수를 정한다. */
export function PhotoImport({ photo, onCreate, onCancel }: PhotoImportProps) {
  const { width, height } = photo.pixels;
  const [ready, setReady] = useState(false);
  const [sensitivity, setSensitivity] = useState(0.5);
  const [crop, setCrop] = useState<Crop | null>(null);
  const [drag, setDrag] = useState<{ from: [number, number]; to: [number, number] } | null>(null);
  const [known, setKnown] = useState<KnownSize>("height");
  const [valueMm, setValueMm] = useState(100);
  const [draft, setDraft] = useState<PhotoDraft | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const svg = useRef<SVGSVGElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    dialog.current?.showModal();
    let stale = false;
    loadPhoto(photo.pixels).then(
      () => !stale && setReady(true),
      (reason) => !stale && setProblem(String(reason)),
    );
    return () => {
      stale = true;
    };
  }, [photo]);

  useEffect(() => {
    if (!ready) return;
    let stale = false;
    tracePhoto({ sensitivity, crop, known, valueMm }).then(
      (next) => {
        if (stale) return;
        setDraft(next);
        setProblem(null);
      },
      (reason) => {
        if (stale) return;
        setDraft(null);
        setProblem(String(reason));
      },
    );
    return () => {
      stale = true;
    };
  }, [ready, sensitivity, crop, known, valueMm]);

  const locate = (event: PointerEvent): [number, number] => {
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(svg.current!.getScreenCTM()!.inverse());
    return [Math.min(width, Math.max(0, at.x)), Math.min(height, Math.max(0, at.y))];
  };
  const box = (d: NonNullable<typeof drag>): Crop => {
    const [x0, x1] = [d.from[0], d.to[0]].sort((a, b) => a - b).map(Math.round);
    const [y0, y1] = [d.from[1], d.to[1]].sort((a, b) => a - b).map(Math.round);
    return [x0, y0, x1 - x0, y1 - y0];
  };
  const endDrag = () => {
    if (!drag) return;
    const next = box(drag);
    setDrag(null);
    // 그냥 누른 것은 영역으로 보지 않는다.
    if (next[2] > 24 && next[3] > 24) setCrop(next);
  };
  const create = async () => {
    if (!draft) return;
    setBusy(true);
    try {
      const image = await keepPhoto(photo.jpeg);
      onCreate(photo.name, { ...draft.wheel, photo: { image, matrix: draft.matrix } });
    } catch (reason) {
      setProblem(String(reason));
      setBusy(false);
    }
  };

  const frame = drag ? box(drag) : crop;
  const section = draft?.section;
  const outer = draft?.wheel.outer;
  const top = outer?.[outer.length - 1];
  return (
    <dialog
      ref={dialog}
      className="photo-import"
      aria-label="사진에서 단면 만들기"
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
      // 앱의 단축키가 창 뒤에서 움직이지 않게 한다.
      onKeyDown={(event) => event.stopPropagation()}
    >
      <svg
        ref={svg}
        viewBox={`0 0 ${width} ${height}`}
        aria-label="사진과 찾은 윤곽"
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          const at = locate(event);
          setDrag({ from: at, to: at });
        }}
        onPointerMove={(event) => drag && setDrag({ ...drag, to: locate(event) })}
        onPointerUp={endDrag}
        onPointerCancel={() => setDrag(null)}
      >
        <image href={photo.url} width={width} height={height} />
        {frame && (
          <path
            className="outside"
            fillRule="evenodd"
            d={`M0,0h${width}v${height}h${-width}ZM${frame[0]},${frame[1]}h${frame[2]}v${frame[3]}h${-frame[2]}Z`}
          />
        )}
        {draft && !drag && outer && top && (
          <g transform={inverse(draft.matrix)} className="traced">
            {/* 어두운 유약 위에서도 보이게 흰 선을 먼저 깐다. */}
            {["under", "line"].map((layer) => (
              <g key={layer} className={layer}>
                {[1, -1].map((side) => (
                  <path key={side} d={smoothPath(outer.map(([x, y]) => [x * side, y]))} />
                ))}
                <path d={`M${-outer[0][0]},0H${outer[0][0]}M${-top[0]},${top[1]}H${top[0]}`} />
                <path className="center" d={`M0,${-top[1] * 0.04}V${top[1] * 1.04}`} />
              </g>
            ))}
          </g>
        )}
      </svg>
      <div className="photo-side">
        <h2>사진에서 단면 만들기</h2>
        <p className="hint">파란 선이 기물의 바깥 선과 맞는지 확인하세요. 세부는 만든 뒤 사진 위에서 점을 끌어 고칩니다.</p>
        <h3>자로 잰 치수</h3>
        <Segmented<KnownSize> label="기준" value={known} options={KNOWN} onChange={setKnown} />
        <NumberField
          label={KNOWN.find((k) => k.value === known)!.label}
          min={5}
          value={valueMm}
          onCommit={setValueMm}
        />
        <h3>윤곽</h3>
        <label className="row slider">
          <span>경계 민감도</span>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={sensitivity}
            onChange={(event) => setSensitivity(Number(event.target.value))}
          />
        </label>
        <p className="hint">그림자까지 잡히면 낮추고, 기물이 덜 잡히면 높입니다. 사진 위를 끌면 그 안에서만 찾습니다.</p>
        {crop && (
          <button className="wide" onClick={() => setCrop(null)}>
            사진 전체에서 찾기
          </button>
        )}
        {section && (
          <dl className="photo-sizes">
            {[
              ["높이", section.heightMm],
              ["입구 지름", section.rimMm],
              ["몸통 지름", section.belly?.diameterMm],
              [draft.wheel.foot ? "굽 지름" : "바닥 지름", section.baseMm],
            ].map(
              ([name, value]) =>
                typeof value === "number" && (
                  <div key={name}>
                    <dt>{name}</dt>
                    <dd>{value.toFixed(1)} mm</dd>
                  </div>
                ),
            )}
          </dl>
        )}
        {draft?.notes.map((note) => (
          <p key={note} className="hint note">
            {note}
          </p>
        ))}
        {problem && <p role="alert">{problem}</p>}
        <span className="grow" />
        <p className="hint">안쪽은 사진에 보이지 않아 벽 두께를 크기에 맞는 값으로 시작합니다.</p>
        <div className="actions">
          <button onClick={onCancel}>취소</button>
          <button className="primary" disabled={!draft || busy} onClick={() => void create()}>
            단면 만들기
          </button>
        </div>
      </div>
    </dialog>
  );
}
