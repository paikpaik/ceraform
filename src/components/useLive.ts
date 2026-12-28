import { useEffect, useRef, useState } from "react";

/** 손을 멈추고 이만큼 지나면 편집 하나로 남긴다. */
const REST_MS = 400;

/**
 * 끄는 동안에는 미리보기만 하고, 멈추면 한 번 확정하는 값.
 * 확정한 값이 문서에서 돌아올 때까지 고른 값을 그대로 보인다.
 */
export function useLive<T>(value: T, onPreview: (value: T | null) => void, onCommit: (value: T) => void) {
  const [draft, setDraft] = useState<T | null>(null);
  const latest = useRef({ draft, value, onPreview, onCommit });
  latest.current = { draft, value, onPreview, onCommit };
  const timer = useRef(0);

  // 확정한 뒤에도 계속 끌고 있으면 그 값은 남긴다.
  useEffect(() => setDraft((now) => (now === value ? null : now)), [value]);
  const finish = () => {
    clearTimeout(timer.current);
    const now = latest.current;
    if (now.draft === null) return;
    if (now.draft !== now.value) now.onCommit(now.draft);
    else {
      setDraft(null);
      now.onPreview(null);
    }
  };
  const flush = useRef(finish);
  flush.current = finish;
  // 다른 객체를 고르며 사라질 때도 고른 값을 잃지 않는다.
  useEffect(() => () => flush.current(), []);

  const change = (next: T) => {
    latest.current.draft = next;
    setDraft(next);
    onPreview(next);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => flush.current(), REST_MS);
  };
  return { shown: draft ?? value, change, finish };
}
