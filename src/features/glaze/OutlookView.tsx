import type { CSSProperties } from "react";
import type { Layer, MixedGlaze } from "../../bridge/model";
import { fire } from "./fired";
import type { Kiln } from "./glazes";
import { outlook, type Outlook } from "./swing";

const stops = ({ band }: Outlook) => ({ "--band": band.join(", ") }) as CSSProperties;

/** 이보다 덜 달라지면 눈에 거의 띄지 않는다. */
const SEEN = 2;

/** 나올 수 있는 색의 폭 한 줄. */
export function ColorBand({ glaze, kiln, layer }: { glaze: MixedGlaze; kiln: Kiln; layer: Layer }) {
  const view = outlook(glaze, kiln, layer);
  const [first] = view.swings;
  return (
    <div className="color-band">
      <span style={stops(view)} role="img" aria-label="나올 수 있는 색의 폭" />
      <small>
        {first.gap >= SEEN ? `${first.cause}에 가장 민감 · ` : ""}추정 오차 {view.doubt.size}
      </small>
    </div>
  );
}

const ADVICE = { own: "", near: " 이 배합을 직접 구운 시편을 넣으면 더 좁아집니다.", guess: " 구운 시편을 넣으면 추정 오차가 줄어듭니다." };

/** 무엇이 색을 얼마나 흔드는지. 크게 흔드는 것부터 보인다. */
export function OutlookView({ glaze, kiln, layer }: { glaze: MixedGlaze; kiln: Kiln; layer: Layer }) {
  const view = outlook(glaze, kiln, layer);
  const { basis } = fire(glaze, kiln.firing, kiln.clay).report;
  return (
    <section className="outlook">
      <h3>
        나올 수 있는 색
        <small>
          구울 때마다 흔들림 {view.size} · 추정 오차 {view.doubt.size}
        </small>
      </h3>
      <ul>
        {[...view.swings, view.doubt].map(({ cause, low, high, gap, flowMm }) => (
          <li key={cause}>
            <span>
              {cause}
              <small>{gap < SEEN ? "거의 그대로" : `색 차이 ${gap.toFixed(0)}`}</small>
            </span>
            {/* 가운데는 지금 추정한 색이다. */}
            <div style={{ "--low": low.color, "--mid": view.color, "--high": high.color } as CSSProperties} />
            <small>{low.label}</small>
            <small>{high.label}</small>
            {Math.abs(flowMm[1] - flowMm[0]) >= 0.5 && (
              <small className="flow">
                흘러내림 {flowMm[0].toFixed(1)}–{flowMm[1].toFixed(1)} mm
              </small>
            )}
          </li>
        ))}
      </ul>
      <p className="hint">가운데가 지금 보이는 색이고, 양쪽은 하나씩만 달라졌을 때의 색입니다. 온도는 녹는 정도와 흘러내림으로만 셈합니다.{ADVICE[basis]}</p>
    </section>
  );
}
