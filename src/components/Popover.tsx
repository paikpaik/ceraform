import { useEffect, useRef, type ReactNode } from "react";

/** 바깥을 누르거나 Esc를 누르면 닫히는 창. */
export function Popover({ children, onClose }: { children: ReactNode; onClose(): void }) {
  const root = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const onDown = (event: PointerEvent) => {
      // 여는 단추를 다시 누르면 단추가 닫는다.
      if (!root.current?.parentElement?.contains(event.target as Node)) close.current();
    };
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && close.current();
    window.addEventListener("pointerdown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, []);
  return (
    <div className="popover" ref={root}>
      {children}
    </div>
  );
}
