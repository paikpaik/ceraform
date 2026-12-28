import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import { Crash } from "./app/Crash";
import "./app/styles.css";

const root = document.getElementById("root")!;
// 맥에서는 창 단추가 도구 모음 위에 놓인다.
if (/Mac/.test(navigator.userAgent)) document.documentElement.classList.add("mac");

if (import.meta.env.VITE_IPC_BENCH) {
  void import("./bench/ipc").then(({ runIpcBench }) => runIpcBench(root));
} else {
  createRoot(root).render(
    <StrictMode>
      <Crash>
        <App />
      </Crash>
    </StrictMode>,
  );
}
