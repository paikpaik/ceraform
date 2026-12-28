import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";
import { chatReady, chatReply, type ChatCall, type ChatResult } from "../../bridge/commands";
import { callTool, type Studio } from "./tools";

/** 대화에서 온 요청을 처리해 답한다. 문서를 바꾸면 무엇을 했는지 화면에 알린다. */
export function useChat(studio: Studio, onEdit: (notice: string) => void) {
  const current = useRef({ studio, onEdit });
  current.current = { studio, onEdit };
  useEffect(() => {
    const answer = async ({ id, tool, arguments: args }: ChatCall) => {
      let result: ChatResult;
      try {
        const { report, picture, notice } = await callTool(tool, args, current.current.studio);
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
    return () => void listening.then((stop) => stop());
  }, []);
}
