import { useState } from "react";
import type { ConeRecord, Firing } from "../../bridge/model";
import { IconButton } from "../../components/IconButton";
import { CONE_NAMES, coneOf, habitOf } from "./firing";

const PLACES = [
  { key: "top", label: "위" },
  { key: "middle", label: "가운데" },
  { key: "bottom", label: "아래" },
] as const;
type Seen = Pick<ConeRecord, (typeof PLACES)[number]["key"]>;
const NONE: Seen = { top: null, middle: null, bottom: null };
const MAX_RECORDS = 20;

const today = () => {
  const now = new Date();
  return [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((part) => String(part).padStart(2, "0")).join("-");
};

/** 콘 기록에서 드러난 버릇 한 줄. */
export function habitText(firing: Firing): string | null {
  const habit = habitOf(firing);
  if (!habit) return null;
  const off = Math.round(habit.offsetC);
  const by = `맞춘 값보다 ${Math.abs(off)}℃ ${off > 0 ? "더" : "덜"}`;
  if (!habit.spreadC) return off === 0 ? "맞춘 값대로 구워집니다" : `${by} 받습니다`;
  return `${off === 0 ? "맞춘 값대로 구워지고" : `${by} 받고`}, 자리에 따라 ±${Math.round(habit.spreadC)}℃ 다릅니다`;
}

/** 구울 때마다 누운 콘을 적어 가마의 버릇을 찾는다. */
export function ConeRecords({ firing, onChange }: { firing: Firing; onChange(cones: ConeRecord[]): void }) {
  const [seen, setSeen] = useState<Seen>(NONE);
  const cones = firing.cones ?? [];
  const add = () => {
    const { peakC, holdMinutes } = firing;
    onChange([...cones, { date: today(), peakC, holdMinutes, ...seen }].slice(-MAX_RECORDS));
    setSeen(NONE);
  };
  return (
    <details className="fine cones">
      <summary>콘 기록{cones.length > 0 && ` ${cones.length}번`}</summary>
      <p className="hint">
        지금 온도와 유지 시간으로 굽고 나서 알맞게 누운 콘을 자리마다 고르세요. 가마가 실제로 받는 열이 추정에 쓰입니다.
      </p>
      <div className="cone-fields">
        {PLACES.map(({ key, label }) => (
          <label key={key}>
            <span>{label}</span>
            <select aria-label={`${label} 콘`} value={seen[key] ?? ""} onChange={(event) => setSeen({ ...seen, [key]: event.target.value || null })}>
              <option value="">–</option>
              {CONE_NAMES.map((name) => (
                <option key={name}>{name}</option>
              ))}
            </select>
          </label>
        ))}
      </div>
      <button className="wide" disabled={!PLACES.some(({ key }) => seen[key])} onClick={add}>
        기록 남기기
      </button>
      {cones.length > 0 && (
        <ul>
          {cones.map((record, i) => (
            <li key={i}>
              <span>
                {record.date} <small>{record.peakC}℃</small>
              </span>
              <small>
                {PLACES.flatMap(({ key, label }) => (record[key] ? `${label} ${record[key]}` : [])).join(" · ")}
              </small>
              <IconButton icon="close" label={`${record.date} 기록 지우기`} onClick={() => onChange(cones.filter((_, k) => k !== i))} />
            </li>
          )).reverse()}
        </ul>
      )}
    </details>
  );
}

/** 이 소성으로 눕는 콘과 그 근거. */
export const coneHint = (firing: Firing) => {
  const habit = habitText(firing);
  return habit ? `이 가마는 ${habit}. 콘 ${coneOf(firing)}번이 눕는 열입니다.` : `유지 시간까지 셈하면 콘 ${coneOf(firing)}번이 눕는 열입니다.`;
};
