import { useEffect, useRef, useState, type RefObject } from "react";

type Area = RefObject<HTMLElement | null>;

/** 파일을 받겠다고 한 화면들. 나중에 연 창이 먼저 받는다. 자리를 정한 화면은 그 위에 놓을 때만 받는다. */
const takers: { area?: Area }[] = [];
const takerAt = (target: EventTarget | null) =>
  takers.findLast(({ area }) => area?.current?.contains(target as Node)) ?? takers.findLast(({ area }) => !area);

/** 파일을 끌어다 놓을 수 있게 한다. `area`가 없으면 창 어디에나 놓는다. 끌고 있는 동안 true. */
export function usePhotoDrop(onDrop: (file: File) => void, area?: Area) {
  const [over, setOver] = useState(false);
  const drop = useRef(onDrop);
  drop.current = onDrop;
  useEffect(() => {
    const me = { area };
    takers.push(me);
    const hasFile = (event: DragEvent) => takerAt(event.target) === me && (event.dataTransfer?.types.includes("Files") ?? false);
    const onOver = (event: DragEvent) => {
      if (!hasFile(event)) return setOver(false);
      event.preventDefault();
      event.dataTransfer!.dropEffect = "copy";
      setOver(true);
    };
    const onLeave = (event: DragEvent) => {
      // 안쪽 요소로 옮겨 갈 때도 불리므로 창을 벗어났을 때만 끝낸다.
      if (!event.relatedTarget) setOver(false);
    };
    const onEnd = (event: DragEvent) => {
      if (!hasFile(event)) return;
      event.preventDefault(); // 막지 않으면 앱 대신 파일이 열린다.
      setOver(false);
      const file = event.dataTransfer!.files[0];
      if (file) drop.current(file);
    };
    window.addEventListener("dragover", onOver);
    window.addEventListener("dragleave", onLeave);
    window.addEventListener("drop", onEnd);
    return () => {
      takers.splice(takers.indexOf(me), 1);
      window.removeEventListener("dragover", onOver);
      window.removeEventListener("dragleave", onLeave);
      window.removeEventListener("drop", onEnd);
    };
  }, [area]);
  return over;
}
