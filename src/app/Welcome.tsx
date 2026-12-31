import { Icon } from "../components/Icon";
import { ExampleCards } from "../features/guide/ExampleCards";
import type { ExampleId } from "../features/guide/examples";
import { WHEEL_ICONS, WHEEL_TEMPLATES, type ShapeKind, type WheelKind } from "../features/objects/presets";

interface WelcomeProps {
  onAdd(kind: ShapeKind | WheelKind): void;
  onOpen(): void;
  onPhoto(): void;
  onExample(id: ExampleId): void;
  onGuide(): void;
}

const HAND = { tray: "판 기물", coil: "코일", freeform: "자유형" } as const;

/** 빈 작업대. 자주 만드는 기형이나 완성된 예제에서 바로 시작한다. */
export function Welcome({ onAdd, onOpen, onPhoto, onExample, onGuide }: WelcomeProps) {
  return (
    <div className="welcome">
      <h1>무엇을 만들까요?</h1>
      <div className="starters">
        {(Object.keys(WHEEL_TEMPLATES) as WheelKind[]).map((kind) => (
          <button key={kind} onClick={() => onAdd(kind)}>
            <Icon name={WHEEL_ICONS[kind]} size={32} />
            {WHEEL_TEMPLATES[kind].name}
          </button>
        ))}
        {(Object.keys(HAND) as (keyof typeof HAND)[]).map((kind) => (
          <button key={kind} onClick={() => onAdd(kind)}>
            <Icon name={kind} size={32} />
            {HAND[kind]}
          </button>
        ))}
        <button title="옆모습 사진을 이 창에 끌어다 놓아도 됩니다" onClick={onPhoto}>
          <Icon name="photo" size={32} />
          사진에서
        </button>
      </div>
      <h2>완성된 예제를 열어 만져 보기</h2>
      <ExampleCards onOpen={onExample} />
      <p>
        <button className="text" onClick={onGuide}>
          사용 가이드
        </button>
        <button className="text" onClick={onOpen}>
          저장한 프로젝트 열기
        </button>
      </p>
    </div>
  );
}
