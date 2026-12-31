import { useEffect, useState } from "react";
import * as api from "../../bridge/commands";
import type { Atmosphere, ConeRecord, Firing } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Section } from "../../components/Section";
import { Segmented } from "../../components/Segmented";
import { TextField } from "../../components/TextField";
import { coneHint, ConeRecords } from "./ConeRecords";
import { ATMOSPHERES, coneOf, COOLINGS, firingText, MAX_PEAK, MIN_PEAK, sameFiring } from "./firing";

const firing = (peakC: number, atmosphere: Atmosphere, holdMinutes: number): Firing => {
  const values = { name: "", peakC, atmosphere, holdMinutes, cooling: "normal" } as const;
  return { ...values, name: firingText(values) };
};
const COMMON = [firing(1250, "reduction", 30), firing(1250, "oxidation", 30), firing(1280, "reduction", 30), firing(1220, "oxidation", 20)];

interface FiringFieldsProps {
  firing: Firing;
  onChange(firing: Firing): void;
  onError(message: string): void;
}

export function FiringFields({ firing, onChange, onError }: FiringFieldsProps) {
  const [mine, setMine] = useState<Firing[]>([]);
  useEffect(() => void api.listFirings().then(setMine, (reason) => onError(String(reason))), [onError]);
  const store = (request: Promise<Firing[]>) => request.then(setMine, (reason) => onError(String(reason)));
  const change = (patch: Partial<Firing>) => {
    const next = { ...firing, ...patch };
    // 이름을 따로 짓지 않았으면 값을 따라간다.
    onChange(firing.name === firingText(firing) ? { ...next, name: firingText(next) } : next);
  };
  const saved = mine.find(({ name }) => name === firing.name);
  const same = (one: Firing) => one.name === firing.name && sameFiring(one, firing);
  const all = [...mine, ...COMMON];
  /** 기록은 가마에 딸린 것이라 이름을 붙여 내 가마에도 남긴다. */
  const record = (cones: ConeRecord[]) => {
    let { name } = firing;
    if (name === firingText(firing)) {
      name = "내 가마";
      for (let i = 2; mine.some((one) => one.name === name); i++) name = `내 가마 ${i}`;
    }
    onChange({ ...firing, name, cones });
    void store(api.saveFiring({ ...(saved ?? firing), name, cones }));
  };

  return (
    <>
      <label className="row">
        <span>내 가마</span>
        <select value={all.findIndex(same)} onChange={(event) => onChange(all[Number(event.target.value)])}>
          <option value={-1} disabled>
            {firing.name}
          </option>
          {mine.length > 0 && (
            <optgroup label="저장한 가마">
              {mine.map((one, i) => (
                <option key={one.name} value={i}>
                  {one.name}
                </option>
              ))}
            </optgroup>
          )}
          <optgroup label="흔한 소성">
            {COMMON.map((one, i) => (
              <option key={one.name} value={mine.length + i}>
                {one.name}
              </option>
            ))}
          </optgroup>
        </select>
      </label>
      <NumberField
        label="최고 온도"
        unit="℃"
        step={5}
        min={MIN_PEAK}
        value={firing.peakC}
        onCommit={(peakC) => change({ peakC: Math.min(MAX_PEAK, Math.max(MIN_PEAK, peakC)) })}
      />
      <label className="row">
        <span>분위기</span>
        <select value={firing.atmosphere} onChange={(event) => change({ atmosphere: event.target.value as Atmosphere })}>
          {ATMOSPHERES.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <NumberField
        label="유지 시간"
        unit="분"
        step={5}
        min={0}
        value={firing.holdMinutes}
        onCommit={(holdMinutes) => change({ holdMinutes: Math.max(0, holdMinutes) })}
      />
      <Segmented label="식히기" value={firing.cooling} options={COOLINGS} onChange={(cooling) => change({ cooling })} />
      <p className="hint">{coneHint(firing)}</p>
      <ConeRecords firing={firing} onChange={record} />
      <TextField label="가마 이름" value={firing.name} onCommit={(name) => onChange({ ...firing, name })} />
      <div className="actions">
        <button disabled={saved && sameFiring(saved, firing)} onClick={() => void store(api.saveFiring(firing))}>
          {saved ? "내 가마 갱신" : "내 가마로 저장"}
        </button>
        {saved && <button onClick={() => void store(api.deleteFiring(saved.name))}>내 가마 삭제</button>}
      </div>
    </>
  );
}

export function FiringPanel(props: FiringFieldsProps) {
  return (
    <Section title="소성" summary={`${firingText(props.firing)} · 콘 ${coneOf(props.firing)}`}>
      <FiringFields {...props} />
    </Section>
  );
}
