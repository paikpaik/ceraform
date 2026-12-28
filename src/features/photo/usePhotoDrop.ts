import { useEffect, useRef, useState } from "react";

/** 창 어디에나 파일을 끌어다 놓을 수 있게 한다. 끌고 있는 동안 true. */
export function usePhotoDrop(onDrop: (file: File) => void) {
  const [over, setOver] = useState(false);
  const drop = useRef(onDrop);
  drop.current = onDrop;
  useEffect(() => {
    const hasFile = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;
    const onOver = (event: DragEvent) => {
      if (!hasFile(event)) return;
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
      window.removeEventListener("dragover", onOver);
      window.removeEventListener("dragleave", onLeave);
      window.removeEventListener("drop", onEnd);
    };
  }, []);
  return over;
}
