import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import type { Place } from "../guide/places";
import { LESSONS, rememberFinished, stepBack, toChoose, type Lesson, type Now } from "./lessons";
import { cardAt, visiblePart } from "./place";

/** 해낸 것을 알아볼 만큼 머문 뒤 다음으로 간다. */
const NEXT_AFTER_MS = 1300;
/** 짚은 곳의 테두리가 바깥으로 띄우는 거리. */
const RING = 4;

interface TutorialProps {
  now: Now;
  /** 오른쪽 묶음을 펴고 그 자리로 간다. */
  onPoint(section: Place): void;
  /** 기물이 잘 보이는 쪽에서 본다. */
  onFace(): void;
  onSave(): void;
  onChat(): void;
  onClose(): void;
}

/** 실제 화면에서 직접 눌러 보며 기물 하나를 만드는 안내. 시킨 일을 하면 다음으로 넘어간다. */
export function Tutorial({ now, onPoint, onFace, onSave, onChat, onClose }: TutorialProps) {
  const [at, setAt] = useState(0);
  const [done, setDone] = useState(false);
  const [found, setFound] = useState(true);
  const start = useRef(now);
  const latest = useRef(now);
  latest.current = now;
  const card = useRef<HTMLElement>(null);
  const ring = useRef<HTMLDivElement>(null);

  const lesson = LESSONS[at] as Lesson | undefined;
  const finished = lesson === undefined;
  const lost = !lesson || done ? null : toChoose(lesson, now);

  const go = (next: number) => {
    start.current = latest.current;
    setDone(false);
    setAt(next);
    if (next === LESSONS.length) rememberFinished();
  };

  useEffect(() => {
    if (!lesson) return;
    const back = stepBack(at, now);
    if (back !== at) go(back);
    // 더 만져 보다 되돌려도 해낸 것은 해낸 것이다.
    else if (!done && lesson.done(now, start.current)) setDone(true);
  }, [now, at, done]);

  useEffect(() => {
    if (!done || !lesson || lesson.stays) return;
    const timer = setTimeout(() => go(at + 1), NEXT_AFTER_MS);
    return () => clearTimeout(timer);
  }, [done, at]);

  const section = lost ? undefined : lesson?.section;
  useEffect(() => {
    if (section) onPoint(section);
  }, [section, at]);

  useEffect(() => {
    if (lesson?.faces) onFace();
  }, [at]);

  const target = lost ? `[data-tour-object="${lost.id}"]` : (lesson?.target ?? ".viewport .canvas");
  const side = lost ? "right" : (lesson?.side ?? "inside");
  // 패널이 스크롤되거나 창 크기가 바뀌어도 짚은 곳을 따라간다.
  useEffect(() => {
    let frame = 0;
    const follow = () => {
      frame = requestAnimationFrame(follow);
      const element = document.querySelector(target);
      const panel = element?.closest(".panel")?.getBoundingClientRect() ?? null;
      const spot = element ? visiblePart(element.getBoundingClientRect(), panel) : null;
      setFound(spot !== null);
      const base = spot ?? document.querySelector(".viewport .canvas")!.getBoundingClientRect();
      const [x, y] = cardAt(base, spot ? side : "inside", { width: card.current!.offsetWidth, height: card.current!.offsetHeight }, { width: innerWidth, height: innerHeight });
      card.current!.style.translate = `${x}px ${y}px`;
      if (!ring.current) return;
      ring.current.hidden = spot === null;
      if (!spot) return;
      ring.current.style.translate = `${spot.left - RING}px ${spot.top - RING}px`;
      ring.current.style.width = `${spot.width + 2 * RING}px`;
      ring.current.style.height = `${spot.height + 2 * RING}px`;
    };
    follow();
    return () => cancelAnimationFrame(frame);
  }, [target, side]);

  // 화면 전체를 짚을 때는 테두리가 뜻이 없다.
  const ringed = !finished && side !== "inside" && !(done && !lesson.stays);
  return (
    <>
      {ringed && <div className="tour-ring" ref={ring} aria-hidden />}
      <section className={done || finished ? "tour done" : "tour"} ref={card} aria-label="따라 하며 배우기">
        <header>
          <small>{finished ? "모두 끝냈습니다" : `${at + 1} / ${LESSONS.length}`}</small>
          <progress value={at + (done ? 1 : 0)} max={LESSONS.length} aria-label="진행" />
          <IconButton icon="close" label="따라 하기 그만두기" onClick={onClose} />
        </header>
        <div aria-live="polite">
          {finished ? (
            <>
              <h2>첫 기물을 완성했습니다</h2>
              <p>오른쪽 순서를 따라가면 실제로 빚을 수 있습니다. 방금 한 일은 “손잡이를 더 크게 해줘”처럼 대화로 시켜도 됩니다.</p>
            </>
          ) : lost ? (
            <>
              <h2>{lesson.title}</h2>
              <p className="todo">왼쪽 목록에서 ‘{lost.name}’{particleFor(lost.name)} 다시 눌러 고르세요.</p>
            </>
          ) : (
            <>
              <h2>
                {done && lesson.key !== "size" && <Icon name="check" size={18} />}
                {lesson.title}
              </h2>
              {(!done || lesson.key === "size") && <p className="todo">{lesson.todo}</p>}
              {done ? <p>{lesson.praise}</p> : lesson.tip && <p>{lesson.tip}</p>}
            </>
          )}
        </div>
        <footer>
          {finished ? (
            <>
              <button onClick={onChat}>대화로 고쳐 보기</button>
              <button onClick={onSave}>저장하기</button>
              <span className="grow" />
              <button className="primary" onClick={onClose}>
                마치기
              </button>
            </>
          ) : (
            <>
              {!found && !lost && lesson.section && <button onClick={() => onPoint(lesson.section!)}>그 자리로 가기</button>}
              <span className="grow" />
              {done && lesson.stays && (
                <button className="primary" onClick={() => go(at + 1)}>
                  다음
                </button>
              )}
            </>
          )}
        </footer>
      </section>
    </>
  );
}

/** 이름 끝에 받침이 있으면 ‘을’, 없으면 ‘를’. */
export function particleFor(name: string): string {
  const code = name.charCodeAt(name.length - 1) - 0xac00;
  return code >= 0 && code < 11172 ? (code % 28 ? "을" : "를") : "을(를)";
}
