import { useRef, useState } from "react";
import type { Generator, Motif, Pattern, Texture } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { RangeField } from "../../components/RangeField";
import { Section } from "../../components/Section";
import { Segmented } from "../../components/Segmented";
import { foundation } from "../objects/presets";
import { shaken } from "../touch/touch";
import { MotifIcon } from "./MotifIcon";
import { MAX_TEXTURES, MOTIF_NAMES, moveTexture, PATTERN_NAMES, readStamp, spotsOf, startTexture, textureName, thicknessOf, whereOf } from "./texture";

const KINDS = Object.keys(PATTERN_NAMES) as Pattern["type"][];
const MOTIFS: Motif[] = [{ type: "flower" }, { type: "leaf" }, { type: "dot" }, { type: "ring" }, { type: "square" }];
/** 벽 두께에서 눌리는 가장 깊은 비율. 기하 엔진의 한도와 같다. */
const DEEPEST = 0.4;

const PRESSES = [
  { value: "pressed", label: "누르기" },
  { value: "raised", label: "돋우기" },
] as const;

/** 한 값만 바꾸는 필드. */
type Field = {
  label: string;
  value: number;
  unit?: string;
  min?: number;
  step?: number;
  whole?: boolean;
  with(value: number): Texture;
};

interface TexturePanelProps {
  generator: Generator;
  textures: Texture[];
  /** 조각하는 동안에는 문양을 가려 둔다. */
  hidden: boolean;
  molded: boolean;
  /** null이면 미리보기를 끝낸다. */
  onPreview(textures: Texture[] | null): void;
  onCommit(textures: Texture[]): void;
  onError(message: string): void;
}

export function TexturePanel({ generator, textures, hidden, molded, onPreview, onCommit, onError }: TexturePanelProps) {
  const [chosen, setChosen] = useState(textures.length - 1);
  const picture = useRef<HTMLInputElement>(null);
  const spots = spotsOf(generator);
  // 실행 취소로 문양이 줄어도 있는 것을 가리킨다.
  const at = Math.min(Math.max(chosen, 0), textures.length - 1);
  const texture = textures[at] as Texture | undefined;
  const wall = thicknessOf(generator);

  const put = (next: Texture) => textures.map((old, i) => (i === at ? next : old));
  const field = ({ with: apply, whole, ...rest }: Field) => {
    const fit = (value: number) => (whole ? Math.round(value) : value);
    return (
      <NumberField
        key={rest.label}
        {...rest}
        onPreview={(value) => onPreview(value === null ? null : put(apply(fit(value))))}
        onCommit={(value) => onCommit(put(apply(fit(value))))}
      />
    );
  };
  const add = (type: Pattern["type"]) => {
    onCommit([...textures, startTexture(type, generator, texture && whereOf(texture))]);
    setChosen(textures.length);
  };

  const fields = (one: Texture) => {
    const { pattern } = one;
    const tune = (patch: object): Texture => ({ ...one, pattern: { ...pattern, ...patch } as Pattern });
    const loose = "loose" in pattern && (
      <RangeField
        label="흐트러짐"
        value={pattern.loose}
        onPreview={(value) => onPreview(value === null ? null : put(tune({ loose: value })))}
        onCommit={(value) => onCommit(put(tune({ loose: value })))}
      />
    );
    if (pattern.type === "stamp") {
      const over = one.lay === "over";
      const mine = pattern.motif.type === "image" ? pattern.motif : null;
      return (
        <>
          <div className="motifs" role="group" aria-label="도장 모양">
            {MOTIFS.map((motif) => (
              <button
                key={motif.type}
                title={MOTIF_NAMES[motif.type]}
                aria-label={MOTIF_NAMES[motif.type]}
                aria-pressed={pattern.motif.type === motif.type}
                onClick={() => onCommit(put(tune({ motif })))}
              >
                <MotifIcon motif={motif} />
              </button>
            ))}
            <button title="그림으로 도장 만들기" aria-label="그림으로 도장 만들기" aria-pressed={mine !== null} onClick={() => picture.current?.click()}>
              {mine ? <MotifIcon motif={mine} /> : <Icon name="photo" size={20} />}
            </button>
          </div>
          <Segmented
            label="방법"
            value={pattern.raised ? "raised" : "pressed"}
            options={PRESSES}
            onChange={(value) => onCommit(put(tune({ raised: value === "raised" })))}
          />
          {field({ label: "도장 크기", value: pattern.sizeMm, min: 2, with: (sizeMm) => tune({ sizeMm }) })}
          {field({ label: over ? "가로 개수" : "한 바퀴 개수", unit: "개", value: pattern.columns, min: 1, step: 1, whole: true, with: (columns) => tune({ columns }) })}
          {field({ label: over ? "세로 개수" : "줄 수", unit: over ? "개" : "줄", value: pattern.rows, min: 1, step: 1, whole: true, with: (rows) => tune({ rows }) })}
          {field({ label: "도장 돌리기", unit: "°", value: pattern.turnDeg, step: 5, with: (turnDeg) => tune({ turnDeg }) })}
          <label className="check">
            <input type="checkbox" checked={pattern.stagger} onChange={(event) => onCommit(put(tune({ stagger: event.target.checked })))} />
            줄마다 엇갈리기
          </label>
        </>
      );
    }
    if (pattern.type === "fingers") {
      return (
        <>
          {field({ label: "손끝 크기", value: pattern.sizeMm, min: 4, with: (sizeMm) => tune({ sizeMm }) })}
          {loose}
          <button className="wide" title="같은 세기로 자국의 자리를 바꿉니다" onClick={() => onCommit(put(tune(shaken(pattern))))}>
            <Icon name="shuffle" size={16} />
            다시 누르기
          </button>
        </>
      );
    }
    return (
      <>
        {field({ label: pattern.type === "comb" ? "빗살 간격" : "올 간격", value: pattern.spacingMm, min: 1, with: (spacingMm) => tune({ spacingMm }) })}
        {field({ label: "방향", unit: "°", value: pattern.angleDeg, step: 5, with: (angleDeg) => tune({ angleDeg }) })}
        {pattern.type === "comb" && field({ label: "물결 높낮이", value: pattern.waveMm, min: 0, with: (waveMm) => tune({ waveMm }) })}
        {pattern.type === "comb" && pattern.waveMm > 0 && field({ label: "물결 길이", value: pattern.wavelengthMm, min: 5, with: (wavelengthMm) => tune({ wavelengthMm }) })}
        {loose}
      </>
    );
  };

  if (!spots.length && !textures.length) return null;
  const round = !["box", "tray", "extrusion"].includes(foundation(generator).type);
  return (
    <Section title="표면 문양" summary={textures.length ? textures.map((one) => PATTERN_NAMES[one.pattern.type]).join(" + ") : "없음"}>
      {textures.length > 0 && (
        <ul className="coats">
          {textures.map((one, i) => (
            <li key={i}>
              <button className="item" aria-pressed={i === at} onClick={() => setChosen(i)}>
                <span>{textureName(one)}</span>
                <small>{spots.find(({ value }) => value === whereOf(one))?.label}</small>
              </button>
              <IconButton
                icon="close"
                label={`${textureName(one)} 지우기`}
                onClick={() => {
                  onCommit(textures.filter((_, k) => k !== i));
                  if (i < at) setChosen(at - 1);
                }}
              />
            </li>
          ))}
        </ul>
      )}
      {textures.length < MAX_TEXTURES && (
        <div className="actions kinds" role="group" aria-label="문양 더하기">
          {KINDS.map((type) => (
            <button key={type} aria-label={`${PATTERN_NAMES[type]} 더하기`} onClick={() => add(type)}>
              <Icon name={type} size={16} />
              {PATTERN_NAMES[type]}
            </button>
          ))}
        </div>
      )}
      {texture && (
        <div className="tuning" key={at}>
          <Segmented label="넣을 곳" value={whereOf(texture)} options={spots} onChange={(where) => onCommit(put(moveTexture(texture, generator, where)))} />
          {fields(texture)}
          {field({ label: "깊이", value: texture.depthMm, min: 0.1, step: 0.1, with: (depthMm) => ({ ...texture, depthMm }) })}
          {texture.lay === "over" ? (
            field({ label: "가장자리에서 띄우기", value: texture.highMm, min: 0, with: (highMm) => ({ ...texture, highMm }) })
          ) : (
            <>
              {field({
                label: texture.side === "inside" && round ? "가운데에서 띄우기" : "아래에서 띄우기",
                value: texture.lowMm,
                min: 0,
                with: (lowMm) => ({ ...texture, lowMm }),
              })}
              {field({ label: "위에서 띄우기", value: texture.highMm, min: 0, with: (highMm) => ({ ...texture, highMm }) })}
            </>
          )}
          {wall !== null && texture.depthMm > DEEPEST * wall && !(texture.pattern.type === "stamp" && texture.pattern.raised) && (
            <p className="hint">벽이 얇아 {Math.round(DEEPEST * wall * 10) / 10} mm까지만 눌립니다.</p>
          )}
          {hidden && <p className="hint">빚는 동안에는 문양을 가려 둡니다. 빚기를 끝내면 그 위에 다시 새겨집니다.</p>}
          {molded && <p className="hint">석고 몰드에는 문양이 들어가지 않습니다. 떠낸 뒤에 새기는 것으로 봅니다.</p>}
        </div>
      )}
      <input
        ref={picture}
        type="file"
        accept="image/*"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (!file || texture?.pattern.type !== "stamp") return;
          const { pattern } = texture;
          void readStamp(file).then(
            (motif) => onCommit(put({ ...texture, pattern: { ...pattern, motif } })),
            (reason: Error) => onError(reason.message),
          );
        }}
      />
    </Section>
  );
}
