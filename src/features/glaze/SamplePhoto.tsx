import { useEffect, useRef, useState, type PointerEvent } from "react";
import type { Layer, Sample } from "../../bridge/model";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import type { LoadedPhoto } from "../photo/image";
import { hexOf, rawThickness } from "./fired";
import { firingText } from "./firing";
import type { Kiln } from "./glazes";
import { readSpot, REFERENCES, referenceProblem, spotProblem, trueColor, type Reading, type Reference, type Spot } from "./spot";

interface SamplePhotoProps {
  photo: LoadedPhoto;
  kiln: Kiln;
  layer: Layer;
  /** 더 넣을 수 있는 시편 수. */
  room: number;
  onAdd(samples: Sample[]): void;
  onCancel(): void;
}

/** 누른 자리와 거기서 읽은 빛. */
interface Place {
  spot: Spot;
  seen: Reading;
}
interface Glazed extends Place {
  thicknessMm: number;
}
/** 다음에 누를 자리. 숫자는 유약 자리의 차례이고, 끝 번호면 새로 더한다. */
type Target = "reference" | "clay" | number;

const round = (mm: number) => Math.round(mm * 100) / 100;

/** 사진에서 기준, 맨흙, 유약을 차례로 눌러 시편의 색을 읽는다. */
export function SamplePhoto({ photo, kiln, layer, room, onAdd, onCancel }: SamplePhotoProps) {
  const { pixels, url } = photo;
  const { width, height } = pixels;
  const side = Math.max(width, height);
  const dialog = useRef<HTMLDialogElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const [kind, setKind] = useState<Reference>("paper");
  const [reference, setReference] = useState<Place | null>(null);
  const [clay, setClay] = useState<Place | null>(null);
  const [glazed, setGlazed] = useState<Glazed[]>([]);
  const [target, setTarget] = useState<Target>("reference");
  const [drag, setDrag] = useState<Spot | null>(null);

  const colorOf = (place: Place | null) => (place && reference ? trueColor(place.seen, reference.seen, kind) : null);
  const bare = colorOf(clay);
  const spots = glazed.map((one) => ({ ...one, color: colorOf(one) }));

  /** 한 시편을 여러 번 담가 단을 낸 경우가 많아, 차례마다 한 번 더 담근 두께로 시작한다. */
  const thicknessAt = (index: number) =>
    round(rawThickness(layer.type === "dip" ? { ...layer, times: Math.min(10, layer.times + index) } : layer));
  const place = (spot: Spot) => {
    const seen = readSpot(pixels, spot);
    if (!seen) return;
    const at = { spot, seen };
    if (target === "reference") {
      setReference(at);
      setTarget(clay ? glazed.length : "clay");
    } else if (target === "clay") {
      setClay(at);
      setTarget(glazed.length);
    } else if (target < glazed.length) {
      setGlazed(glazed.map((one, i) => (i === target ? { ...one, ...at } : one)));
      setTarget(glazed.length);
    } else if (glazed.length < room) {
      setGlazed([...glazed, { ...at, thicknessMm: thicknessAt(glazed.length) }]);
      setTarget(glazed.length + 1);
    }
  };
  const locate = (event: PointerEvent) => {
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(svg.current!.getScreenCTM()!.inverse());
    return { x: at.x, y: at.y };
  };
  const usual = side * 0.016;
  const add = () =>
    onAdd(spots.map(({ thicknessMm, color }) => ({ thicknessMm, color: color!, clayColor: bare!, firing: kiln.firing })));

  const name = REFERENCES.find(({ value }) => value === kind)!.label;
  const ask =
    target === "reference"
      ? `시편 바로 옆의 ${name}를 누르세요`
      : target === "clay"
        ? "유약이 없는 맨흙 부분을 누르세요"
        : target < glazed.length
          ? `유약 ${target + 1}의 자리를 다시 누르세요`
          : glazed.length === 0
            ? "유약을 입힌 부분을 누르세요"
            : "두께가 다른 부분이 있으면 이어서 누르세요";
  const marks = [
    { key: "reference" as Target, spot: reference?.spot, text: "기준" },
    { key: "clay" as Target, spot: clay?.spot, text: "흙" },
    ...glazed.map(({ spot }, i) => ({ key: i as Target, spot, text: String(i + 1) })),
  ];
  const pick = (to: Target, label: string, color: string | null, value = color) => (
    <button className="spot" aria-pressed={target === to} title={color ? "눌러서 자리를 다시 고르기" : undefined} onClick={() => setTarget(to)}>
      <span className="chip" style={color ? { background: color } : undefined} />
      {label}
      <small>{value ?? "아직 없음"}</small>
    </button>
  );
  const warn = (problem: string | null) =>
    problem && (
      <p className="hint warn" role="status">
        {problem}
      </p>
    );
  return (
    <dialog
      ref={dialog}
      className="photo-import"
      aria-label="사진에서 시편 색 읽기"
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
        aria-label="시편 사진"
        onPointerDown={(event) => {
          const at = locate(event);
          if (event.button !== 0 || at.x < 0 || at.y < 0 || at.x >= width || at.y >= height) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          setDrag({ ...at, radius: usual });
        }}
        onPointerMove={(event) => {
          if (!drag) return;
          const at = locate(event);
          setDrag({ ...drag, radius: Math.min(side / 6, Math.max(usual, Math.hypot(at.x - drag.x, at.y - drag.y))) });
        }}
        onPointerUp={() => {
          if (drag) place(drag);
          setDrag(null);
        }}
        onPointerCancel={() => setDrag(null)}
      >
        <image href={url} width={width} height={height} />
        {marks.map(
          ({ key, spot, text }) =>
            spot && (
              <g key={key} className={key === target ? "mark picked" : "mark"}>
                <circle cx={spot.x} cy={spot.y} r={spot.radius} />
                <text x={spot.x} y={spot.y - spot.radius - side * 0.01} fontSize={side * 0.024}>
                  {text}
                </text>
              </g>
            ),
        )}
        {drag && (
          <g className="mark picked">
            <circle cx={drag.x} cy={drag.y} r={drag.radius} />
          </g>
        )}
      </svg>
      <div className="photo-side">
        <h2>사진에서 시편 색 읽기</h2>
        <p className="ask" aria-live="polite">
          {ask}
        </p>
        <p className="hint">누른 채 끌면 더 넓게 읽습니다. 비친 빛은 빼고 평균을 냅니다.</p>
        <h3>밝기 기준</h3>
        <Segmented<Reference> label="기준" value={kind} options={REFERENCES} onChange={setKind} />
        {pick("reference", name, reference && hexOf(reference.seen.light), reference && "사진의 색")}
        {reference && warn(referenceProblem(reference.seen))}
        <h3>시편</h3>
        {pick("clay", "맨흙", bare)}
        {clay && warn(spotProblem(clay.seen))}
        {spots.map(({ color, thicknessMm, seen }, i) => (
          <div key={i} className="glazed">
            <div>
              {pick(i, `유약 ${i + 1}`, color)}
              <IconButton
                icon="close"
                label={`유약 ${i + 1} 빼기`}
                onClick={() => {
                  setGlazed(glazed.filter((_, k) => k !== i));
                  setTarget(reference ? (clay ? glazed.length - 1 : "clay") : "reference");
                }}
              />
            </div>
            <NumberField
              label="굽기 전 두께"
              step={0.1}
              min={0.05}
              value={thicknessMm}
              onCommit={(value) =>
                setGlazed(glazed.map((one, k) => (k === i ? { ...one, thicknessMm: Math.min(20, Math.max(0.05, value)) } : one)))
              }
            />
            {warn(spotProblem(seen))}
          </div>
        ))}
        {glazed.length > 0 && (
          <p className="hint">
            {layer.type === "dip"
              ? "두께는 배합 창의 농도와 시간에서 구했고, 차례마다 한 번 더 담근 것으로 넣었습니다. 잰 값이 있으면 고치세요."
              : "두께가 서로 다르면 잰 값으로 고치세요."}
          </p>
        )}
        <span className="grow" />
        <div className="photo-end">
          <p className="hint">{firingText(kiln.firing)}으로 구운 시편으로 넣습니다.</p>
          <div className="actions">
            <button onClick={onCancel}>취소</button>
            <button className="primary" disabled={!bare || !glazed.length} onClick={add}>
              시편 {glazed.length > 1 ? `${glazed.length}개 ` : ""}넣기
            </button>
          </div>
        </div>
      </div>
    </dialog>
  );
}
