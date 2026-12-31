import { Icon } from "../components/Icon";
import { ExampleCards } from "../features/guide/ExampleCards";
import type { ExampleId } from "../features/guide/examples";
import { hasFinished } from "../features/tutorial/lessons";
import { WHEEL_ICONS, WHEEL_TEMPLATES, type ShapeKind, type WheelKind } from "../features/objects/presets";

interface WelcomeProps {
  onAdd(kind: ShapeKind | WheelKind): void;
  onOpen(): void;
  onPhoto(): void;
  onExample(id: ExampleId): void;
  onGuide(): void;
  onTutorial(): void;
}

const HAND = { tray: "판 기물", coil: "코일", freeform: "자유형" } as const;

/** 빈 작업대. 자주 만드는 기형이나 완성된 예제에서 바로 시작한다. */
export function Welcome({ onAdd, onOpen, onPhoto, onExample, onGuide, onTutorial }: WelcomeProps) {
  const fresh = !hasFinished();
  return (
    <div className="welcome">
      <h1>무엇을 만들까요?</h1>
      {fresh && (
        <button className="first-time" onClick={onTutorial}>
          <Icon name="coil" size={32} />
          <span>
            <strong>처음이신가요? 따라 하며 배우기</strong>
            <small>하나씩 직접 눌러 보며 손잡이 달린 기물을 만듭니다</small>
          </span>
          <Icon name="chevron" size={16} />
        </button>
      )}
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
        {!fresh && (
          <button className="text" onClick={onTutorial}>
            따라 하며 배우기
          </button>
        )}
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
