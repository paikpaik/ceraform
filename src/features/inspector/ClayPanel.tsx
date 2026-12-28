import { useCallback, useEffect, useState } from "react";
import * as api from "../../bridge/commands";
import type { Clay } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { TextField } from "../../components/TextField";

interface ClayPanelProps {
  clay: Clay;
  onChange(clay: Clay): void;
  onError(message: string): void;
}

const sameValues = (a: Clay, b: Clay) =>
  a.name === b.name &&
  a.dryingRate === b.dryingRate &&
  a.firingRate === b.firingRate &&
  a.densityGPerCm3 === b.densityGPerCm3 &&
  a.source === b.source;

export function ClayPanel({ clay, onChange, onError }: ClayPanelProps) {
  const [presets, setPresets] = useState<Clay[]>([]);
  const fail = useCallback((reason: unknown) => onError(String(reason)), [onError]);
  const reload = useCallback(() => api.listClays().then(setPresets, fail), [fail]);
  useEffect(() => void reload(), [reload]);

  const save = async (value: Clay) => {
    try {
      onChange(await api.saveClay(value));
      await reload();
    } catch (reason) {
      fail(reason);
    }
  };
  const current = presets.find((preset) => preset.presetId === clay.presetId);
  const total = 1 - (1 - clay.dryingRate) * (1 - clay.firingRate);

  return (
    <section>
      <h2>점토</h2>
      <label className="field">
        <span>내 프리셋</span>
        <select
          value={current?.presetId ?? ""}
          onChange={(event) => {
            const preset = presets.find(({ presetId }) => presetId === event.target.value);
            if (preset) onChange(preset);
          }}
        >
          <option value="" disabled>
            {presets.length ? "선택하세요" : "저장한 프리셋 없음"}
          </option>
          {presets.map((preset) => (
            <option key={preset.presetId} value={preset.presetId!}>
              {preset.name}
            </option>
          ))}
        </select>
      </label>
      <TextField label="이름" value={clay.name} onCommit={(name) => onChange({ ...clay, name })} />
      <div className="grid-3">
        <NumberField
          label="건조"
          unit="%"
          value={clay.dryingRate * 100}
          onCommit={(value) => onChange({ ...clay, dryingRate: value / 100 })}
        />
        <NumberField
          label="소성"
          unit="%"
          value={clay.firingRate * 100}
          onCommit={(value) => onChange({ ...clay, firingRate: value / 100 })}
        />
        <NumberField
          label="밀도"
          unit="g/cm³"
          value={clay.densityGPerCm3}
          onCommit={(densityGPerCm3) => onChange({ ...clay, densityGPerCm3 })}
        />
      </div>
      <label className="check">
        <input
          type="checkbox"
          checked={clay.source === "measured"}
          onChange={(event) => onChange({ ...clay, source: event.target.checked ? "measured" : "example" })}
        />
        직접 잰 값
      </label>
      <p className="hint">
        전체 수축률 {(total * 100).toFixed(2)}%
        {clay.source === "example" && " · 예시 값입니다. 사용하는 점토로 재서 바꿔 주세요."}
      </p>
      <div className="grid-2">
        <button onClick={() => void save({ ...clay, presetId: null })}>새 프리셋 저장</button>
        <button
          disabled={!current || sameValues(current, clay)}
          onClick={() => void save(clay)}
        >
          프리셋 갱신
        </button>
        {current && (
          <button onClick={() => void api.deleteClay(current.presetId!).then(reload, fail)}>
            프리셋 삭제
          </button>
        )}
      </div>
    </section>
  );
}
