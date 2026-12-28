import { Icon } from "../components/Icon";
import { WHEEL_ICONS, WHEEL_TEMPLATES, type ShapeKind, type WheelKind } from "../features/objects/presets";

interface WelcomeProps {
  onAdd(kind: ShapeKind | WheelKind): void;
  onOpen(): void;
  onPhoto(): void;
}

/** 빈 작업대. 자주 만드는 기형에서 바로 시작한다. */
export function Welcome({ onAdd, onOpen, onPhoto }: WelcomeProps) {
  return (
    <div className="welcome">
      <h1>무엇을 만들까요?</h1>
      <div className="starters">
        {(Object.keys(WHEEL_TEMPLATES) as WheelKind[]).map((kind) => (
          <button key={kind} onClick={() => onAdd(kind)}>
            <Icon name={WHEEL_ICONS[kind]} size={44} />
            {WHEEL_TEMPLATES[kind].name}
          </button>
        ))}
        <button onClick={onPhoto}>
          <Icon name="photo" size={44} />
          사진에서
        </button>
      </div>
      <p>기물 옆모습 사진이나 그림을 이 창에 끌어다 놓아도 됩니다.</p>
      <p>
        왼쪽에서 핸드빌딩 형태를 고르거나{" "}
        <button className="text" onClick={onOpen}>
          저장한 프로젝트를 여세요
        </button>
      </p>
    </div>
  );
}
