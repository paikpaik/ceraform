import { listen } from "@tauri-apps/api/event";
import { useEffect, useMemo, useRef } from "react";
import { chatReady, chatReply, type ChatCall, type ChatResult } from "../../bridge/commands";
import { Ledger } from "./ledger";
import { callTool, TURN, type Studio } from "./tools";

/** 손을 뗀 뒤 마지막 획이나 이동이 줄을 설 때까지 두는 틈. */
const SETTLE_MS = 120;

/** 사용자가 누르고 있는 동안에는 기다린다. 끌던 것을 대화가 바꾸면 놓을 때 서로 덮어쓴다. */
function watchHand() {
  let held = false;
  let waiting: (() => void)[] = [];
  const down = () => void (held = true);
  const up = () => {
    held = false;
    const ready = waiting;
    waiting = [];
    setTimeout(() => ready.forEach((go) => go()), SETTLE_MS);
  };
  const ends = ["pointerup", "pointercancel", "blur"] as const;
  window.addEventListener("pointerdown", down, true);
  ends.forEach((name) => window.addEventListener(name, up, true));
  return {
    idle: async () => {
      while (held) await new Promise<void>((go) => waiting.push(go));
    },
    stop: () => {
      window.removeEventListener("pointerdown", down, true);
      ends.forEach((name) => window.removeEventListener(name, up, true));
      up();
    },
  };
}

/** 대화에서 온 요청을 처리해 답한다. 문서를 바꾸면 무엇을 했는지 화면에 알린다. 앱 안의 대화가 쓰는 길을 돌려준다. */
export function useChat(studio: Omit<Studio, "ledger" | "idle">, onEdit: (notice: string) => void) {
  const current = useRef({ studio, onEdit });
  current.current = { studio, onEdit };
  const ledger = useRef<Ledger>(null);
  ledger.current ??= new Ledger();
  const hand = useRef<ReturnType<typeof watchHand>>(null);
  const full = useRef(() => ({ ...current.current.studio, ledger: ledger.current!, idle: () => hand.current!.idle() }));

  useEffect(() => {
    const watching = watchHand();
    hand.current = watching;
    const answer = async ({ id, tool, arguments: args }: ChatCall) => {
      let result: ChatResult;
      try {
        const { report, picture, notice } = await callTool(tool, args, full.current());
        const text = typeof report === "string" ? report : JSON.stringify(report);
        result = { content: [{ type: "text", text }] };
        if (picture) result.content.push({ type: "image", data: picture.slice(picture.indexOf(",") + 1), mimeType: "image/jpeg" });
        if (notice) current.current.onEdit(notice);
      } catch (reason) {
        const text = reason instanceof Error ? reason.message : String(reason);
        result = { content: [{ type: "text", text }], isError: true };
      }
      await chatReply(id, result);
    };
    const listening = listen<ChatCall>("chat", ({ payload }) => void answer(payload));
    listening.then(chatReady).catch((reason) => console.warn("대화 연결을 열지 못했습니다:", reason));
    return () => {
      watching.stop();
      void listening.then((stop) => stop());
    };
  }, []);

  return useMemo(
    () => ({
      begin: (talk: string, fresh: boolean) => TURN.begin(talk, fresh, full.current()),
      end: () => TURN.end(full.current()),
      undo: (steps: number, revision: number) => TURN.undo(steps, revision, full.current()),
    }),
    [],
  );
}

export type Turn = ReturnType<typeof useChat>;
