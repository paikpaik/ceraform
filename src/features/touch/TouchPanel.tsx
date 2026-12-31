import { useEffect, useState } from "react";
import { touchLimits } from "../../bridge/commands";
import type { Generator, Touch, TouchLimits } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { NumberField } from "../../components/NumberField";
import { RangeField } from "../../components/RangeField";
import { Section } from "../../components/Section";
import { hasCoils, shaken, startTouch, takesTouch, touchText } from "./touch";

interface TouchPanelProps {
  generator: Generator;
  touch: Touch | null;
  /** 조각하는 동안에는 반듯하게 펴 둔다. */
  hidden: boolean;
  molded: boolean;
  /** null이면 미리보기를 끝낸다. */
  onPreview(touch: Touch | null): void;
  onCommit(touch: Touch | null): void;
}

export function TouchPanel({ generator, touch, hidden, molded, onPreview, onCommit }: TouchPanelProps) {
  const [limits, setLimits] = useState<TouchLimits | null>(null);
  const on = touch !== null;
  useEffect(() => {
    if (!on) return;
    let stale = false;
    touchLimits(generator).then(
      (next) => !stale && setLimits(next),
      () => !stale && setLimits(null),
    );
    return () => {
      stale = true;
    };
  }, [generator, on]);

  if (!takesTouch(generator) && !touch) return null;
  const coiled = hasCoils(generator);
  if (!touch) {
    return (
      <Section title="손맛" summary="없음">
        <button className="wide" onClick={() => onCommit(startTouch(generator))}>
          <Icon name="hand" size={16} />
          손맛 주기
        </button>
        <p className="hint">벽과 입구를 손으로 만든 것처럼 흐트러뜨립니다. 바깥 크기는 그대로입니다.</p>
      </Section>
    );
  }
  const length = (label: string, key: "swayMm" | "rimMm") => (
    <NumberField
      label={label}
      value={touch[key]}
      min={0}
      step={0.5}
      onPreview={(value) => onPreview(value === null ? null : { ...touch, [key]: value })}
      onCommit={(value) => onCommit({ ...touch, [key]: value })}
    />
  );
  const over = (value: number, limit: number | undefined) => limit !== undefined && value > limit + 0.05;
  const mm = (value: number) => Math.floor(value * 10) / 10;
  return (
    <Section title="손맛" summary={touchText(touch, coiled)}>
      {length("벽 휘어짐", "swayMm")}
      {over(touch.swayMm, limits?.swayMm) && <p className="hint">가장 좁은 곳에 맞춰 {mm(limits!.swayMm)} mm까지만 휩니다.</p>}
      {length("입구 높낮이", "rimMm")}
      {over(touch.rimMm, limits?.rimMm) && <p className="hint">기물이 낮아 {mm(limits!.rimMm)} mm까지만 낮아집니다.</p>}
      {coiled && (
        <RangeField
          label="코일 들쭉날쭉"
          value={touch.coil}
          onPreview={(coil) => onPreview(coil === null ? null : { ...touch, coil })}
          onCommit={(coil) => onCommit({ ...touch, coil })}
        />
      )}
      <div className="actions">
        <button title="같은 세기로 다른 모양을 냅니다" onClick={() => onCommit(shaken(touch))}>
          <Icon name="shuffle" size={16} />
          다시 흔들기
        </button>
        <button onClick={() => onCommit(null)}>반듯하게</button>
      </div>
      {hidden && <p className="hint">빚는 동안에는 반듯하게 펴 둡니다. 빚기를 끝내면 다시 휩니다.</p>}
      {molded && <p className="hint">석고 몰드는 손맛을 주기 전의 반듯한 모양으로 만듭니다.</p>}
    </Section>
  );
}
