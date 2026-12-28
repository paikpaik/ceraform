import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import "./app/styles.css";

const root = document.getElementById("root")!;

if (import.meta.env.VITE_IPC_BENCH) {
  void import("./bench/ipc").then(({ runIpcBench }) => runIpcBench(root));
} else {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
