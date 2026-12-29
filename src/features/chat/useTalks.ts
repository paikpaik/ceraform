import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../../bridge/commands";
import type { LoadedPhoto } from "../photo/image";
import type { Turn } from "./useChat";
import { bookFrom, doingFrom, messageWith, newTalk, put, THINKING, write, type Book, type Item, type Line } from "./talk";

const SAVE_AFTER_MS = 600;

const base64 = async (blob: Blob) => {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let raw = "";
  for (let i = 0; i < bytes.length; i += 0x8000) raw += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(raw);
};

/** 대화에 남겨 둘 작은 사진. */
async function thumbnail(jpeg: Blob): Promise<string> {
  const image = await createImageBitmap(jpeg);
  const scale = Math.min(1, 320 / Math.max(image.width, image.height));
  const canvas = new OffscreenCanvas(Math.max(1, Math.round(image.width * scale)), Math.max(1, Math.round(image.height * scale)));
  canvas.getContext("2d")!.drawImage(image, 0, 0, canvas.width, canvas.height);
  image.close();
  return `data:image/jpeg;base64,${await base64(await canvas.convertToBlob({ type: "image/jpeg", quality: 0.8 }))}`;
}

/** 열려 있는 프로젝트의 대화들과, 지금 오가는 말. */
export function useTalks(project: string, turnOf: Turn, onTrouble: () => void) {
  const [book, setBook] = useState<Book | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  /** 답하는 중이면 하고 있는 일. 글을 쓰는 동안은 빈 글. */
  const [doing, setDoing] = useState<string | null>(null);
  const running = useRef<{ id: string; stopped: boolean } | null>(null);
  const trouble = useRef(onTrouble);
  trouble.current = onTrouble;

  const change = useCallback((id: string, next: (items: Item[]) => Item[]) => {
    setBook((old) => old && put(old, id, (talk) => ({ ...talk, items: next(talk.items) })));
  }, []);
  const push = useCallback((id: string, item: Item) => change(id, (items) => [...items, item]), [change]);

  useEffect(() => {
    let left = false;
    setBook(null);
    void api.loadTalks(project).then(
      (saved) => {
        if (left) return;
        const next = bookFrom(project, saved);
        loaded.current = next;
        setBook(next);
        setOpenId(next.talks[0]?.id ?? null);
      },
      () => {
        if (left) return;
        loaded.current = bookFrom(project, null);
        setBook(loaded.current);
      },
    );
    return () => {
      left = true;
      // 다른 프로젝트를 열었는데 앞의 대화가 이어서 고치면 안 된다.
      stop();
    };
  }, [project]);

  // 저장을 기다리는 동안 다른 프로젝트로 넘어가도 앞의 것을 잃지 않게 한다.
  const unsaved = useRef<Book | null>(null);
  const loaded = useRef<Book | null>(null);
  useEffect(() => {
    const save = () => {
      const waiting = unsaved.current;
      unsaved.current = null;
      if (waiting) void api.saveTalks(waiting.project, waiting).catch((reason) => console.warn("대화를 저장하지 못했습니다:", reason));
    };
    if (unsaved.current && unsaved.current.project !== book?.project) save();
    if (!book || book === loaded.current) return;
    unsaved.current = book;
    const timer = setTimeout(save, SAVE_AFTER_MS);
    return () => clearTimeout(timer);
  }, [book]);

  function stop() {
    if (!running.current) return;
    running.current.stopped = true;
    void api.chatStop();
  }

  /** 한 번 묻고 끝날 때까지 받는다. 이어 갈 세션이 없어졌으면 "lost". */
  const exchange = (id: string, message: string, photos: string[], session: string | null) =>
    new Promise<"done" | "lost">((resolve, reject) => {
      let said = false;
      let failed: string | null = null;
      const take = (line: Line) => {
        if (line.type === "closed") {
          const lost = /no conversation found/i.test(`${failed ?? ""} ${line.complaint ?? ""}`);
          if (running.current?.stopped) push(id, { type: "note", text: "멈췄습니다" });
          else if (lost && session && !said) return resolve("lost");
          else if (failed !== null || !line.ok) {
            push(id, { type: "alert", text: failed || line.complaint || "Claude Code가 답하지 못하고 끝났습니다" });
            trouble.current();
          }
          return resolve("done");
        }
        if (line.type === "result" && line.is_error) failed = line.result ?? "";
        if (line.type === "system" || line.type === "result") {
          const next = line.session_id;
          if (next && !failed) setBook((old) => old && put(old, id, (talk) => (talk.session === next ? talk : { ...talk, session: next })));
        }
        const now = doingFrom(line);
        if (now !== null) setDoing(now);
        if (line.type === "stream_event") {
          said ||= now === "";
          change(id, (items) => write(items, line));
        }
      };
      api.chatSend(message, photos, session, take).then(() => {
        // 켜지는 사이에 멈췄으면 그때는 멈출 것이 없었다.
        if (running.current?.stopped) void api.chatStop();
      }, reject);
    });

  const send = async (text: string, photos: LoadedPhoto[]) => {
    if (running.current || !book) return;
    const talk = book.talks.find((one) => one.id === openId) ?? newTalk();
    const { id } = talk;
    const turn = { id, stopped: false };
    running.current = turn;
    setDoing(THINKING);
    setOpenId(id);
    try {
      const [images, thumbs] = await Promise.all([
        Promise.all(photos.map((photo) => base64(photo.jpeg))),
        Promise.all(photos.map((photo) => thumbnail(photo.jpeg))),
      ]);
      const you: Item = { type: "you", text, photos: thumbs, touched: [] };
      setBook((old) => {
        if (!old) return old;
        const known = old.talks.some((one) => one.id === id) ? old : { ...old, talks: [talk, ...old.talks] };
        return put(known, id, (one) => ({ ...one, at: Date.now(), items: [...one.items, you] }));
      });
      // 이어 갈 세션이 없으면 Claude는 지금 모습을 전혀 모른다.
      const begin = (fresh: boolean) => turnOf.begin(id, fresh);
      const { changes, context } = await begin(!talk.session);
      if (changes.length) change(id, (items) => items.map((item) => (item === you ? { ...you, touched: changes } : item)));
      if (turn.stopped) push(id, { type: "note", text: "멈췄습니다" });
      else if ((await exchange(id, messageWith({ ...context, changes }, text, talk.session ? [] : talk.items), images, talk.session)) === "lost") {
        const again = await begin(true);
        await exchange(id, messageWith(again.context, text, talk.items), images, null);
      }
    } catch (reason) {
      push(id, { type: "alert", text: reason instanceof Error ? reason.message : String(reason) });
      trouble.current();
    }
    try {
      const { steps, revision, undoable } = await turnOf.end();
      if (undoable) push(id, { type: "undo", steps, revision });
    } catch {
      // 문서를 읽지 못하면 한 번에 되돌리는 단추만 없다.
    }
    running.current = null;
    setDoing(null);
  };

  const undo = async (item: Extract<Item, { type: "undo" }>) => {
    if (!openId) return;
    try {
      await turnOf.undo(item.steps, item.revision);
      change(openId, (items) => items.map((one) => (one === item ? { type: "note", text: "이 답이 바꾼 것을 되돌렸습니다" } : one)));
    } catch (reason) {
      push(openId, { type: "alert", text: (reason as Error).message });
    }
  };

  return {
    /** Claude가 문서를 바꿨다. 여기서 시킨 일이면 대화에 적고 true. */
    hear: (text: string) => {
      if (!running.current) return false;
      push(running.current.id, { type: "edit", text });
      return true;
    },
    ready: book !== null && book.project === project,
    talks: book?.talks ?? [],
    talk: book?.talks.find((one) => one.id === openId) ?? null,
    open: setOpenId,
    remove: (id: string) => setBook((old) => old && { ...old, talks: old.talks.filter((one) => one.id !== id) }),
    doing,
    send,
    stop,
    undo,
  };
}
