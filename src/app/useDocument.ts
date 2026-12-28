import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../bridge/commands";
import type { DocumentView, Edit } from "../bridge/model";

/**
 * Rust가 가진 문서의 사본. 모든 요청을 한 줄로 세워, 앞선 편집이 끝난 뒤의 revision으로 보낸다.
 */
export function useDocument() {
  const [document, setDocument] = useState<DocumentView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latest = useRef<DocumentView | null>(null);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  /** 앞선 요청이 모두 끝난 뒤의 문서로 처리한다. 실패는 부른 쪽이 다룬다. */
  const enqueue = useCallback(<T>(task: (current: DocumentView | null) => Promise<T>): Promise<T> => {
    const result = queue.current.then(() => task(latest.current));
    queue.current = result.catch(() => {});
    return result;
  }, []);

  /** 실패하면 화면에 알리고 undefined. */
  const run = useCallback(
    async <T>(task: (revision: number) => Promise<T>): Promise<T | undefined> => {
      try {
        const value = await enqueue((current) => task(current?.revision ?? 0));
        setError(null);
        return value;
      } catch (reason) {
        setError(String(reason));
        return undefined;
      }
    },
    [enqueue],
  );

  const accept = useCallback((next: DocumentView | null) => {
    if (!next) return false;
    latest.current = next;
    setDocument(next);
    return true;
  }, []);

  /** 새로 만든 객체의 ID를 돌려준다. 거부되면 undefined. */
  const edit = useCallback(
    (command: Edit) =>
      run(async (revision) => {
        const { document: next, createdId } = await api.applyCommand(revision, command);
        accept(next);
        return createdId;
      }),
    [run, accept],
  );

  /** 조각 획을 문서에 남긴다. 거부되면 false. */
  const endStroke = useCallback(
    async () =>
      (await run(async (revision) => {
        const applied = await api.sculptEnd(revision);
        if (applied) accept(applied.document);
        return true;
      })) ?? false,
    [run, accept],
  );

  /** 문서를 통째로 돌려주는 요청. 취소하거나 실패하면 false나 undefined. */
  const load = useCallback(
    (request: (revision: number) => Promise<DocumentView | null>) =>
      run(async (revision) => accept(await request(revision))),
    [run, accept],
  );

  useEffect(() => {
    void load(api.getDocument);
  }, [load]);

  return { document, error, setError, enqueue, accept, run, edit, endStroke, load };
}
