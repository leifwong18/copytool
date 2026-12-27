import React, { useEffect, useState, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Check, Loader2, UploadCloud, MessageCircle } from "lucide-react";
import { api } from "../api";
import type { BallSyncPayload } from "../types";

const INITIAL_STATE: BallSyncPayload = {
  status: "idle",
  label: "拖入打印",
  countdownSecs: null,
  countdownPct: null,
  printerName: "CopyTool",
  wechatWatchEnabled: false,
  autoPrintEnabled: true,
};

export const FloatingBallApp: React.FC = () => {
  const [state, setState] = useState<BallSyncPayload>(INITIAL_STATE);
  const [draggingFile, setDraggingFile] = useState(false);
  const dragStartRef = useRef<{ x: number; y: number; started: boolean } | null>(
    null
  );

  useEffect(() => {
    document.documentElement.classList.add("ball-mode");
    document.body.classList.add("ball-mode");

    let unlistenState: (() => void) | undefined;
    let unlistenDrag: (() => void) | undefined;

    (async () => {
      // Seed initial config so WeChat indicator and printer name are accurate immediately on boot
      try {
        const cfg = await api.getConfig();
        setState((prev) => ({
          ...prev,
          printerName: cfg.lastPrintSettings?.printerName || prev.printerName,
          wechatWatchEnabled: cfg.wechatWatchEnabled,
          autoPrintEnabled: cfg.autoPrintEnabled,
        }));
      } catch {
        // Ignore; live sync event will follow
      }

      unlistenState = await listen<BallSyncPayload>("ball-state", (ev) => {
        setState(ev.payload);
      });

      unlistenDrag = await getCurrentWebview().onDragDropEvent((ev) => {
        if (ev.payload.type === "over" || ev.payload.type === "enter") {
          setDraggingFile(true);
        } else if (ev.payload.type === "leave") {
          setDraggingFile(false);
        } else if (ev.payload.type === "drop") {
          setDraggingFile(false);
          if (ev.payload.paths && ev.payload.paths.length > 0) {
            void api.ballTriggerFiles(ev.payload.paths);
          }
        }
      });
    })();

    return () => {
      unlistenState?.();
      unlistenDrag?.();
    };
  }, []);

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    dragStartRef.current = { x: e.clientX, y: e.clientY, started: false };
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    const start = dragStartRef.current;
    if (!start || start.started) return;
    const dx = Math.abs(e.clientX - start.x);
    const dy = Math.abs(e.clientY - start.y);
    if (dx > 4 || dy > 4) {
      start.started = true;
      void getCurrentWindow().startDragging();
    }
  };

  const handleMouseUp = () => {
    const start = dragStartRef.current;
    dragStartRef.current = null;
    if (start && !start.started) {
      if (state.status === "countdown") {
        void api.ballTriggerCancel();
        void api.openMainFromBall();
      } else if (state.status === "wechat_alert") {
        void api.openMainFromBall("open-wechat");
      }
    }
  };

  const handleDoubleClick = () => {
    void api.openMainFromBall();
  };

  const pct = state.countdownPct ?? 0;
  const radius = 34;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - Math.max(0, Math.min(100, pct)) / 100);

  const isDone = state.status === "done";
  const isCountdown = state.status === "countdown";
  const isPrinting = state.status === "printing";
  const isWeChatAlert = state.status === "wechat_alert";

  // Clean Apple Liquid Glass circular orb styling — compact soft shadow that never clips at window bounds
  const orbStyle: React.CSSProperties = draggingFile
    ? {
        background:
          "linear-gradient(155deg, rgba(64,156,255,0.95) 0%, rgba(0,122,255,0.97) 100%)",
        boxShadow:
          "0 4px 14px rgba(0,122,255,0.36), inset 0 1.5px 1px rgba(255,255,255,0.75), inset 0 -2px 5px rgba(0,60,180,0.25)",
      }
    : isDone || isWeChatAlert
    ? {
        background:
          "linear-gradient(155deg, rgba(72,216,108,0.95) 0%, rgba(52,199,89,0.97) 100%)",
        boxShadow:
          "0 4px 14px rgba(52,199,89,0.34), inset 0 1.5px 1px rgba(255,255,255,0.75)",
      }
    : isCountdown || isPrinting
    ? {
        background:
          "linear-gradient(155deg, rgba(45,146,255,0.94) 0%, rgba(0,122,255,0.96) 100%)",
        boxShadow:
          "0 4px 14px rgba(0,122,255,0.35), inset 0 1.5px 1px rgba(255,255,255,0.72)",
      }
    : {
        background:
          "radial-gradient(circle at 30% 22%, rgba(255,255,255,0.97) 0%, rgba(242,247,255,0.90) 58%, rgba(226,236,250,0.86) 100%)",
        boxShadow:
          "0 4px 14px rgba(15,23,42,0.18), 0 1px 3px rgba(15,23,42,0.10), inset 0 1.5px 1.5px rgba(255,255,255,0.98), inset 0 -2px 4px rgba(0,122,255,0.10)",
        border: "1px solid rgba(255,255,255,0.92)",
      };

  const iconColor =
    draggingFile || isDone || isWeChatAlert || isCountdown || isPrinting
      ? "text-white"
      : "text-[#007AFF]";

  return (
    <div className="w-screen h-screen bg-transparent flex items-center justify-center select-none overflow-hidden">
      <div
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onDoubleClick={handleDoubleClick}
        title={`${state.printerName} · 拖入文件即打印 · 双击展开主窗`}
        className="relative w-[76px] h-[76px] rounded-full flex items-center justify-center cursor-grab active:cursor-grabbing"
      >
        {(draggingFile || isWeChatAlert) && (
          <div className="absolute inset-0 rounded-full bg-[#007AFF]/20 animate-ping pointer-events-none" />
        )}

        {isCountdown && (
          <svg
            className="absolute inset-0 w-full h-full -rotate-90 pointer-events-none"
            viewBox="0 0 76 76"
          >
            <circle
              cx="38"
              cy="38"
              r={radius}
              fill="none"
              stroke="rgba(0,122,255,0.22)"
              strokeWidth="3.5"
            />
            <circle
              cx="38"
              cy="38"
              r={radius}
              fill="none"
              stroke="#007AFF"
              strokeWidth="3.5"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
              style={{ transition: "stroke-dashoffset 100ms linear" }}
            />
          </svg>
        )}

        <div
          style={orbStyle}
          className={`relative w-[64px] h-[64px] rounded-full flex items-center justify-center transition-transform duration-200 ${
            draggingFile ? "scale-110" : "hover:scale-[1.04]"
          } ${iconColor}`}
        >
          {/* Specular top liquid-glass sheen */}
          <div
            aria-hidden
            className="pointer-events-none absolute top-[3px] left-[12px] right-[12px] h-[18px] rounded-full"
            style={{
              background:
                "linear-gradient(180deg, rgba(255,255,255,0.62) 0%, rgba(255,255,255,0) 100%)",
            }}
          />

          {draggingFile ? (
            <UploadCloud className="w-7 h-7 animate-bounce" strokeWidth={2} />
          ) : isPrinting ? (
            <Loader2 className="w-7 h-7 animate-spin" strokeWidth={2.1} />
          ) : isDone ? (
            <Check className="w-7 h-7" strokeWidth={2.7} />
          ) : isCountdown ? (
            <span className="text-[22px] font-semibold leading-none tabular-nums">
              {state.countdownSecs !== null ? Math.ceil(state.countdownSecs) : ""}
            </span>
          ) : isWeChatAlert ? (
            <MessageCircle className="w-6 h-6" strokeWidth={2} />
          ) : (
            <img
              src="/app-icon.png"
              alt="CopyTool"
              className="w-9 h-9 object-contain pointer-events-none select-none"
              draggable={false}
            />
          )}
        </div>

        {/* Minimal Apple Green indicator dot when WeChat watcher is active */}
        {state.wechatWatchEnabled &&
          state.status === "idle" &&
          !draggingFile && (
            <span
              title="微信文件监听中"
              className="absolute top-1.5 right-1.5 w-3 h-3 rounded-full bg-[#34C759] ring-2 ring-white shadow-xs"
            />
          )}
      </div>
    </div>
  );
};
