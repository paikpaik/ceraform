import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { Icon } from "./Icon";

const KEY = "ceraform.sections";

/** 접어 둔 묶음은 다른 객체를 골라도, 앱을 다시 켜도 접혀 있다. */
const remembered: Record<string, boolean> = (() => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, boolean>;
  } catch {
    return {};
  }
})();

/** 지금 짚어 보일 묶음의 제목. 접혀 있으면 펴고 그 자리로 옮겨 간다. */
export const Pointed = createContext<string | null>(null);

interface SectionProps {
  title: string;
  /** 접혀 있어도 보이는 짧은 요약. */
  summary?: ReactNode;
  defaultOpen?: boolean;
  children: ReactNode;
}

export function Section({ title, summary, defaultOpen = true, children }: SectionProps) {
  const [open, setOpen] = useState(remembered[title] ?? defaultOpen);
  const root = useRef<HTMLElement>(null);
  const pointed = useContext(Pointed) === title;
  useEffect(() => {
    if (!pointed) return;
    setOpen(true);
    root.current!.scrollIntoView({ block: "start" });
  }, [pointed]);
  return (
    <section className={pointed ? "section pointed" : "section"} ref={root}>
      <h2>
        <button
          type="button"
          aria-expanded={open}
          onClick={() => {
            setOpen(!open);
            remembered[title] = !open;
            localStorage.setItem(KEY, JSON.stringify(remembered));
          }}
        >
          <Icon name="chevron" size={12} />
          {title}
          {summary && <small>{summary}</small>}
        </button>
      </h2>
      {open && <div className="section-body">{children}</div>}
    </section>
  );
}
