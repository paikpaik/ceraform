import { useState } from "react";
import type { SceneObject } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { ExampleCards } from "./ExampleCards";
import { EXAMPLES, type ExampleId } from "./examples";
import { targetFor, type Go } from "./places";
import { findTopics, REACH, type Topic } from "./topics";

interface GuideDockProps {
  objects: SceneObject[];
  selected: SceneObject | null;
  /** 지금 열려 있는 예제. */
  trying: ExampleId | null;
  onGo(go: Go): void;
  /** `then`을 주면 예제를 연 뒤 그곳으로 간다. */
  onExample(id: ExampleId, then?: Go): void;
  onTutorial(): void;
  onClose(): void;
}

/** 하고 싶은 일로 기능을 찾고 바로 그 자리로 가는 패널. */
export function GuideDock({ objects, selected, trying, onGo, onExample, onTutorial, onClose }: GuideDockProps) {
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const searching = query.trim() !== "";
  const groups = findTopics(query);
  const example = EXAMPLES.find(({ id }) => id === trying);

  const action = ({ go, label, example }: Topic) => {
    if (!go) return null;
    if (targetFor(go, objects, selected) !== undefined) {
      return <button onClick={() => onGo(go)}>{label ?? (go.to === "section" ? `‘${go.title}’ 열기` : "바로 가기")}</button>;
    }
    return example && <button onClick={() => onExample(example, go.to === "section" ? go : undefined)}>예제에서 보기</button>;
  };

  return (
    <section className="talk guide" aria-label="가이드">
      <header>
        <h2>가이드</h2>
        <span className="grow" />
        <IconButton icon="close" label="가이드 닫기" onClick={onClose} />
      </header>
      <div className="guide-body">
        {example && !searching && (
          <div className="trying">
            <h3>{example.name} 예제에서 해 볼 것</h3>
            <ol>
              {example.tries.map(({ text, go }) => (
                <li key={text}>
                  <span>
                    {text}{" "}
                    {go?.to === "section" && (
                      <button className="text" aria-label={`‘${go.title}’ 보기`} onClick={() => onGo(go)}>
                        {go.title}
                      </button>
                    )}
                  </span>
                </li>
              ))}
            </ol>
            <p className="hint">마음껏 고쳐도 예제는 그대로 남아 있습니다.</p>
          </div>
        )}
        <input
          type="text"
          aria-label="하고 싶은 일 찾기"
          placeholder="하고 싶은 일 찾기"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        {!searching && !example && (
          <button className="wide" onClick={onTutorial}>
            <Icon name="hand" size={16} />
            따라 하며 배우기
          </button>
        )}
        {groups.map(({ title, topics }) => (
          <div className="topics" key={title}>
            <h3>{title}</h3>
            <ul>
              {topics.map((topic) => {
                const shown = searching || open === topic.title;
                return (
                  <li key={topic.title}>
                    <button className="item" aria-expanded={shown} onClick={() => setOpen(shown ? null : topic.title)}>
                      <Icon name={topic.icon} />
                      <span>{topic.title}</span>
                    </button>
                    {shown && (
                      <div className="how">
                        <p>{topic.how}</p>
                        {action(topic)}
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          </div>
        ))}
        {searching && groups.length === 0 && <p className="hint">맞는 항목이 없습니다. 다른 말로 찾아 보세요.</p>}
        {!searching && (
          <>
            <div className="topics">
              <h3>예제</h3>
              <ExampleCards onOpen={onExample} />
            </div>
            <div className="reach">
              <h3>어디까지 되나요</h3>
              {REACH.map(({ title, items }) => (
                <div key={title}>
                  <h4>{title}</h4>
                  <ul>
                    {items.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          </>
        )}
      </div>
    </section>
  );
}
