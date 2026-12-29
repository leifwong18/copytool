import React, { useEffect, useState, useRef, useCallback } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { CheckCircle2, AlertCircle, Info, X } from "lucide-react";
import { api } from "./api";
import type {
  AppConfig,
  HistoryEntry,
  LoadedDocumentInfo,
  PreviewResponse,
  PrintProgressEvent,
  PrintSettings,
  PrinterInfo,
  SystemCapabilities,
} from "./types";
import { TopBar } from "./components/TopBar";
import { DropStage } from "./components/DropStage";
import { PaperPreview } from "./components/PaperPreview";
import { FileQueuePanel, type QueueItem } from "./components/FileQueuePanel";
import { ControlDock } from "./components/ControlDock";
import { HistoryDrawer } from "./components/HistoryDrawer";
import { SettingsModal } from "./components/SettingsModal";
import { WeChatDrawer } from "./components/WeChatDrawer";
import { MiniWindow } from "./components/MiniWindow";
import { LanTransferModal } from "./components/LanTransferModal";

interface ToastMessage {
  id: number;
  kind: "success" | "error" | "info";
  text: string;
}

const DEFAULT_SETTINGS: PrintSettings = {
  printerName: "",
  paperCode: 9,
  paperWidthMm: 210,
  paperHeightMm: 297,
  copies: 1,
  orientation: "auto",
  scaleMode: "fit",
  colorMode: "color",
  duplex: "simplex",
  nUp: "one",
  marginPreset: "normal",
  customMarginMm: 10,
  pageRange: "",
  pageSubset: "all",
  reverseOrder: false,
  collate: true,
  printQuality: "standard",
  skipBlankPages: false,
  extraRotationDeg: 0,
  mirrorHorizontal: false,
  brightness: 0,
  contrast: 0,
  watermarkText: "",
  watermarkOpacity: 16,
  showPageNumbers: false,
  whitenBackground: false,
  invoiceCutLine: false,
  excludedPages: [],
  perPageRotations: {},
};

const DEFAULT_CONFIG: AppConfig = {
  autoPrintEnabled: true,
  autoPrintCountdownSecs: 3,
  autoPrintMaxPagesGuard: 20,
  duplicateGuardSecs: 10,
  theme: "system",
  hotFolderPath: null,
  hotFolderEnabled: false,
  lastPrintSettings: DEFAULT_SETTINGS,
  alwaysOnTop: false,
  forceForegroundOnIncoming: true,
  miniAlwaysOnTop: true,
  closeToTray: true,
  soundFeedback: true,
  autoClearAfterPrint: false,
  previewDpi: 120,
  showMarginGuide: true,
  wechatWatchEnabled: false,
  wechatAutoPrint: false,
  wechatCustomDir: null,
  floatingBallEnabled: false,
  requestAdminOnStartup: false,
  hardwareGpuDisabled: false,
};

function playSoftSuccessChime() {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(587.33, now); // D5
    osc.frequency.exponentialRampToValueAtTime(880, now + 0.14); // A5
    gain.gain.setValueAtTime(0.08, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.28);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.3);
    window.setTimeout(() => void ctx.close(), 400);
  } catch {
    // Ignore if audio context is unavailable
  }
}

export default function App() {
  const [printers, setPrinters] = useState<PrinterInfo[]>([]);
  const [refreshingPrinters, setRefreshingPrinters] = useState(false);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [settings, setSettings] = useState<PrintSettings>(DEFAULT_SETTINGS);
  const [capabilities, setCapabilities] = useState<SystemCapabilities | null>(null);

  const [queue, setQueue] = useState<QueueItem[]>([]);
  const [activeDocId, setActiveDocId] = useState<string | null>(null);
  const [sheetIndex, setSheetIndex] = useState(0);
  const [preview, setPreview] = useState<PreviewResponse | null>(null);
  const [loadingFiles, setLoadingFiles] = useState(false);
  const [loadingPreview, setLoadingPreview] = useState(false);

  const [isDraggingOver, setIsDraggingOver] = useState(false);
  const [printing, setPrinting] = useState(false);
  const [progress, setProgress] = useState<PrintProgressEvent | null>(null);

  const [countdownRemainingMs, setCountdownRemainingMs] = useState<number | null>(null);
  const [countdownTotalMs, setCountdownTotalMs] = useState(3000);
  const [guardBanner, setGuardBanner] = useState<string | null>(null);
  const autoPrintTargetIdsRef = useRef<string[]>([]);
  const countdownDeadlineRef = useRef<number | null>(null);
  const pendingPrintIdsRef = useRef<string[]>([]);

  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [wechatOpen, setWechatOpen] = useState(false);
  const [wechatHasUnread, setWechatHasUnread] = useState(false);
  const [lanModalOpen, setLanModalOpen] = useState(false);
  const [lanRunning, setLanRunning] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [miniMode, setMiniMode] = useState(false);
  const [miniJustFinished, setMiniJustFinished] = useState(false);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);

  const configRef = useRef(config);
  configRef.current = config;
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const printersRef = useRef(printers);
  printersRef.current = printers;
  const printingRef = useRef(printing);
  printingRef.current = printing;
  const activeDocIdRef = useRef(activeDocId);
  activeDocIdRef.current = activeDocId;
  const printersInFlightRef = useRef(false);

  const pushToast = useCallback((kind: ToastMessage["kind"], text: string) => {
    const id = Date.now() + Math.random();
    setToasts((prev) => [...prev.slice(-3), { id, kind, text }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  }, []);

  const selectedPrinter =
    printers.find((p) => p.name === settings.printerName) ?? printers[0] ?? null;

  const activeItem = queue.find((q) => q.doc.id === activeDocId) ?? null;

  const cancelCountdown = useCallback(() => {
    countdownDeadlineRef.current = null;
    setCountdownRemainingMs(null);
    autoPrintTargetIdsRef.current = [];
  }, []);

  const closeAllOverlays = useCallback(() => {
    setSettingsOpen(false);
    setWechatOpen(false);
    setHistoryOpen(false);
    setLanModalOpen(false);
  }, []);

  const persistConfig = useCallback((nextCfg: AppConfig) => {
    configRef.current = nextCfg;
    setConfig(nextCfg);
    api.saveConfig(nextCfg).catch((err) => {
      console.error("Failed to save config:", err);
    });
  }, []);

  const refreshPrinters = useCallback(async () => {
    setRefreshingPrinters(true);
    try {
      const list = await api.listPrinters();
      setPrinters(list);
      setSettings((prev) => {
        if (prev.printerName && list.some((p) => p.name === prev.printerName)) {
          return prev;
        }
        const preferred = list[0];
        if (!preferred) return prev;
        const paper =
          preferred.paperSizes.find((ps) => ps.code === preferred.defaultPaperCode) ??
          preferred.paperSizes[0];
        return {
          ...prev,
          printerName: preferred.name,
          paperCode: paper?.code ?? 9,
          paperWidthMm: paper?.widthMm ?? 210,
          paperHeightMm: paper?.heightMm ?? 297,
          duplex: preferred.supportsDuplex ? prev.duplex : "simplex",
        };
      });
    } catch (e) {
      pushToast("error", `获取打印机列表失败: ${String(e)}`);
    } finally {
      setRefreshingPrinters(false);
    }
  }, [pushToast]);

  // Execute printing for a list of doc IDs sequentially (queues concurrent triggers & resolves printers on demand)
  const runPrintDocs = useCallback(
    async (docIds: string[]) => {
      if (docIds.length === 0) return;
      if (printingRef.current) {
        const existing = new Set(pendingPrintIdsRef.current);
        for (const id of docIds) {
          if (!existing.has(id)) {
            pendingPrintIdsRef.current.push(id);
          }
        }
        return;
      }

      let curPrinters = printersRef.current;
      if (curPrinters.length === 0) {
        try {
          curPrinters = await api.listPrinters();
          printersRef.current = curPrinters;
          setPrinters(curPrinters);
        } catch {
          curPrinters = [];
        }
      }

      const curSettings = settingsRef.current;
      const targetPrinter =
        curPrinters.find((p) => p.name === curSettings.printerName) ??
        curPrinters.find((p) => p.isDefault) ??
        curPrinters[0];

      if (!targetPrinter) {
        pushToast("error", "未检测到可用打印机，请先在系统中安装或连接打印机");
        return;
      }

      if (targetPrinter.severity === "offline") {
        pushToast("error", `打印机「${targetPrinter.name}」当前处于脱机状态，请检查连接`);
        return;
      }

      cancelCountdown();
      printingRef.current = true;
      setPrinting(true);
      setGuardBanner(null);

      const baseSettings: PrintSettings = {
        ...curSettings,
        printerName: targetPrinter.name,
      };
      const cleanSharedSettings: PrintSettings = {
        ...baseSettings,
        excludedPages: [],
        perPageRotations: {},
      };

      let successCount = 0;
      const processedIds = [...docIds];
      try {
        for (const docId of processedIds) {
          setQueue((prev) =>
            prev.map((q) =>
              q.doc.id === docId ? { ...q, status: "printing", error: undefined } : q
            )
          );
          // Only apply per-document page exclusions & single-page rotations to the active document
          // so batch printing all queued files never leaks Doc A's exclusions onto Doc B!
          const docSettings =
            docId === activeDocIdRef.current ? baseSettings : cleanSharedSettings;
          try {
            const entry = await api.printDocument(docId, docSettings);
            successCount += 1;
            setQueue((prev) =>
              prev.map((q) => (q.doc.id === docId ? { ...q, status: "done" } : q))
            );
            setHistory((prev) => [entry, ...prev].slice(0, 100));
          } catch (err) {
            const msg = String(err);
            setQueue((prev) =>
              prev.map((q) =>
                q.doc.id === docId ? { ...q, status: "error", error: msg } : q
              )
            );
            pushToast("error", `打印失败: ${msg}`);
          }
        }
      } finally {
        printingRef.current = false;
        setPrinting(false);
        setProgress(null);
      }

      if (successCount > 0) {
        if (configRef.current.soundFeedback) {
          playSoftSuccessChime();
        }
        pushToast(
          "success",
          `已成功发送 ${successCount} 个文档至「${targetPrinter.name}」`
        );
        persistConfig({
          ...configRef.current,
          lastPrintSettings: cleanSharedSettings,
        });

        // Show crisp checkmark celebration in Mini Mode and auto-clear if enabled
        setMiniJustFinished(true);
        window.setTimeout(() => setMiniJustFinished(false), 2000);

        if (configRef.current.autoClearAfterPrint) {
          for (const doneId of processedIds) {
            api.removeDocument(doneId).catch(() => {});
          }
          setQueue((prev) => {
            const next = prev.filter((q) => !processedIds.includes(q.doc.id));
            if (activeDocIdRef.current && processedIds.includes(activeDocIdRef.current)) {
              setActiveDocId(next[0]?.doc.id ?? null);
              setSheetIndex(0);
            }
            return next;
          });
        }
      }

      // Drain any auto-print documents that arrived while we were busy printing
      if (pendingPrintIdsRef.current.length > 0) {
        const nextBatch = [...pendingPrintIdsRef.current];
        pendingPrintIdsRef.current = [];
        void runPrintDocs(nextBatch);
      }
    },
    [cancelCountdown, persistConfig, pushToast]
  );

  // Trigger auto-print countdown if enabled (or forced by WeChat auto-print) and safe
  const maybeScheduleAutoPrint = useCallback(
    (
      loadedDocs: LoadedDocumentInfo[],
      dupWarnings: { docId: string; fileName: string; secondsAgo: number }[],
      forceAutoPrint?: boolean
    ) => {
      const cfg = configRef.current;
      if ((!cfg.autoPrintEnabled && !forceAutoPrint) || loadedDocs.length === 0) return;

      const totalPages = loadedDocs.reduce((acc, d) => acc + d.pageCount, 0);
      if (totalPages > cfg.autoPrintMaxPagesGuard) {
        setGuardBanner(
          `防误打保护：本次共 ${totalPages} 页（超过 ${cfg.autoPrintMaxPagesGuard} 页阈值），已自动暂停，请检查预览后点击打印。`
        );
        return;
      }

      if (dupWarnings.length > 0) {
        const w = dupWarnings[0];
        setGuardBanner(
          `防重复提醒：「${w.fileName}」在 ${w.secondsAgo} 秒前刚刚打印过，已暂停自动打印，确认需要请手动点击打印。`
        );
        return;
      }

      setGuardBanner(null);
      const ids = loadedDocs.map((d) => d.id);
      if (cfg.autoPrintCountdownSecs <= 0) {
        void runPrintDocs(ids);
      } else {
        autoPrintTargetIdsRef.current = ids;
        const totalMs = cfg.autoPrintCountdownSecs * 1000;
        countdownDeadlineRef.current = Date.now() + totalMs;
        setCountdownTotalMs(totalMs);
        setCountdownRemainingMs(totalMs);
      }
    },
    [runPrintDocs]
  );

  // Handle incoming file paths (drag-drop, file picker, hot folder, right-click menu, floating ball, WeChat)
  const ingestPaths = useCallback(
    async (
      paths: string[],
      opts?: {
        silentBackground?: boolean;
        forcePrintNow?: boolean;
        forceAutoPrint?: boolean;
        skipAutoPrint?: boolean;
      }
    ) => {
      if (!paths || paths.length === 0) return;
      setLoadingFiles(true);
      setGuardBanner(null);
      cancelCountdown();
      try {
        const res = await api.loadFiles(paths, opts?.silentBackground);
        if (res.errors.length > 0) {
          pushToast("error", res.errors[0]);
        }
        if (res.loaded.length > 0) {
          closeAllOverlays();
          setQueue((prev) => [
            ...prev,
            ...res.loaded.map((doc) => ({ doc, status: "ready" as const })),
          ]);
          setActiveDocId(res.loaded[0].id);
          setSheetIndex(0);
          if (opts?.forcePrintNow) {
            void runPrintDocs(res.loaded.map((d) => d.id));
          } else if (!opts?.skipAutoPrint) {
            maybeScheduleAutoPrint(
              res.loaded,
              res.duplicateWarnings,
              opts?.forceAutoPrint
            );
          }
        }
      } catch (e) {
        pushToast("error", `加载文件失败: ${String(e)}`);
      } finally {
        setLoadingFiles(false);
      }
    },
    [cancelCountdown, closeAllOverlays, maybeScheduleAutoPrint, pushToast, runPrintDocs]
  );

  const handlePasteClipboard = useCallback(async () => {
    setLoadingFiles(true);
    setGuardBanner(null);
    cancelCountdown();
    try {
      const res = await api.pasteClipboard();
      if (res.errors.length > 0) {
        pushToast("info", res.errors[0]);
      }
      if (res.loaded.length > 0) {
        closeAllOverlays();
        setQueue((prev) => [
          ...prev,
          ...res.loaded.map((doc) => ({ doc, status: "ready" as const })),
        ]);
        setActiveDocId(res.loaded[0].id);
        setSheetIndex(0);
        pushToast("success", `已从剪贴板导入「${res.loaded[0].fileName}」`);
        maybeScheduleAutoPrint(res.loaded, res.duplicateWarnings);
      }
    } catch (e) {
      pushToast("info", String(e));
    } finally {
      setLoadingFiles(false);
    }
  }, [cancelCountdown, closeAllOverlays, maybeScheduleAutoPrint, pushToast]);

  // Initial bootstrap (progressive: config & startup files never wait on slow printer enumeration)
  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const [caps, cfg, hist, startupFiles] = await Promise.all([
          api.getCapabilities(),
          api.getConfig(),
          api.getHistory(),
          api.getPendingStartupFiles(),
        ]);
        if (!active) return;
        configRef.current = { ...DEFAULT_CONFIG, ...cfg };
        const initialSettings = {
          ...DEFAULT_SETTINGS,
          ...cfg.lastPrintSettings,
          excludedPages: [],
          perPageRotations: {},
        };
        settingsRef.current = initialSettings;
        setCapabilities(caps);
        setConfig({ ...DEFAULT_CONFIG, ...cfg });
        setHistory(hist);
        setSettings(initialSettings);

        // Load any files passed via Windows right-click menu or command line immediately
        if (startupFiles.length > 0) {
          void ingestPaths(startupFiles);
        }

        // Enumerate printers concurrently so slow network printers never stall startup
        const list = await api.listPrinters();
        if (!active) return;
        printersRef.current = list;
        setPrinters(list);

        const preferred =
          list.find((p) => p.name === cfg.lastPrintSettings.printerName) ??
          list.find((p) => p.isDefault) ??
          list[0];
        if (preferred) {
          const paper =
            preferred.paperSizes.find(
              (ps) => ps.code === cfg.lastPrintSettings.paperCode
            ) ??
            preferred.paperSizes.find(
              (ps) => ps.code === preferred.defaultPaperCode
            ) ??
            preferred.paperSizes[0];
          setSettings((prev) => {
            const next = {
              ...prev,
              printerName: preferred.name,
              paperCode: paper?.code ?? 9,
              paperWidthMm: paper?.widthMm ?? 210,
              paperHeightMm: paper?.heightMm ?? 297,
              duplex: preferred.supportsDuplex ? prev.duplex : "simplex",
            };
            settingsRef.current = next;
            return next;
          });
        }
      } catch (e) {
        if (active) {
          pushToast("error", `初始化失败: ${String(e)}`);
        }
      }
    })();
    return () => {
      active = false;
    };
  }, [ingestPaths, pushToast]);

  // Listen to Tauri native Drag & Drop, print progress, hot-folder & single-instance files
  useEffect(() => {
    let unlistenDrag: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;
    let unlistenIncoming: (() => void) | undefined;
    let unlistenBallFiles: (() => void) | undefined;
    let unlistenWeChat: (() => void) | undefined;
    let unlistenMainAction: (() => void) | undefined;
    let unlistenBallToggle: (() => void) | undefined;
    let unlistenTopmost: (() => void) | undefined;

    (async () => {
      unlistenDrag = await getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          setIsDraggingOver(true);
        } else if (event.payload.type === "leave") {
          setIsDraggingOver(false);
        } else if (event.payload.type === "drop") {
          setIsDraggingOver(false);
          if (event.payload.paths && event.payload.paths.length > 0) {
            void ingestPaths(event.payload.paths);
          }
        }
      });

      unlistenProgress = await listen<PrintProgressEvent>(
        "print-progress",
        (event) => {
          setProgress(event.payload);
        }
      );

      unlistenIncoming = await listen<string[]>("incoming-files", (event) => {
        if (event.payload && event.payload.length > 0) {
          void ingestPaths(event.payload);
        }
      });

      // Files dropped directly onto the Floating Ball:
      // Auto-print silently when autoPrintEnabled is ON; in manual mode pop main window to preview!
      unlistenBallFiles = await listen<string[]>(
        "ball-incoming-files",
        (event) => {
          if (event.payload && event.payload.length > 0) {
            const autoOn = configRef.current.autoPrintEnabled;
            void ingestPaths(event.payload, { silentBackground: autoOn });
            if (!autoOn) {
              void api.forceForeground().catch(() => {});
            }
          }
        }
      );

      // New files detected in WeChat received folder
      unlistenWeChat = await listen<string[]>("wechat-new-files", (event) => {
        if (!event.payload || event.payload.length === 0) return;
        const cfg = configRef.current;
        if (cfg.wechatAutoPrint) {
          void ingestPaths(event.payload, {
            silentBackground: cfg.floatingBallEnabled,
            forceAutoPrint: true,
          });
          pushToast("info", `捕捉到微信新文件，已自动准备打印`);
        } else {
          setWechatHasUnread(true);
          const name = event.payload[0].split(/[\\/]/).pop() ?? "新文件";
          pushToast("info", `微信收到新文档「${name}」，点击顶部「微信」即可速打`);
        }
      });

      unlistenMainAction = await listen<string>("main-action", (event) => {
        if (event.payload === "open-wechat") {
          setWechatHasUnread(false);
          setWechatOpen(true);
        } else if (event.payload === "paste-clipboard") {
          void handlePasteClipboard();
        } else if (event.payload === "cancel-countdown") {
          cancelCountdown();
        }
      });

      unlistenBallToggle = await listen<boolean>(
        "floating-ball-changed",
        (event) => {
          setConfig((prev) => ({
            ...prev,
            floatingBallEnabled: Boolean(event.payload),
          }));
        }
      );

      unlistenTopmost = await listen<boolean>(
        "always-on-top-changed",
        (event) => {
          setConfig((prev) => ({ ...prev, alwaysOnTop: Boolean(event.payload) }));
        }
      );
    })();

    return () => {
      unlistenDrag?.();
      unlistenProgress?.();
      unlistenIncoming?.();
      unlistenBallFiles?.();
      unlistenWeChat?.();
      unlistenMainAction?.();
      unlistenBallToggle?.();
      unlistenTopmost?.();
    };
  }, [cancelCountdown, handlePasteClipboard, ingestPaths, pushToast]);

  // Sync live state to the Floating Ball window whenever enabled
  useEffect(() => {
    if (!config.floatingBallEnabled) return;
    const status = printing
      ? "printing"
      : miniJustFinished
      ? "done"
      : countdownRemainingMs !== null
      ? "countdown"
      : wechatHasUnread
      ? "wechat_alert"
      : "idle";
    const pct =
      countdownRemainingMs !== null && countdownTotalMs > 0
        ? (countdownRemainingMs / countdownTotalMs) * 100
        : null;
    api
      .ballSyncState({
        status,
        label: activeItem?.doc.fileName ?? "拖入打印",
        countdownSecs:
          countdownRemainingMs !== null ? countdownRemainingMs / 1000 : null,
        countdownPct: pct,
        printerName: selectedPrinter?.name ?? "CopyTool",
        wechatWatchEnabled: config.wechatWatchEnabled,
        autoPrintEnabled: config.autoPrintEnabled,
      })
      .catch(() => {});
  }, [
    activeItem?.doc.fileName,
    config.autoPrintEnabled,
    config.floatingBallEnabled,
    config.wechatWatchEnabled,
    countdownRemainingMs,
    countdownTotalMs,
    miniJustFinished,
    printing,
    selectedPrinter?.name,
    wechatHasUnread,
  ]);

  // Lightweight periodic printer status check (every 15s while app is visible, non-overlapping)
  useEffect(() => {
    const id = window.setInterval(() => {
      if (
        document.visibilityState === "visible" &&
        !printingRef.current &&
        !printersInFlightRef.current
      ) {
        printersInFlightRef.current = true;
        api
          .listPrinters()
          .then((list) => setPrinters(list))
          .catch(() => {})
          .finally(() => {
            printersInFlightRef.current = false;
          });
      }
    }, 15000);
    return () => window.clearInterval(id);
  }, []);

  // Auto-print wall-clock countdown ticker (immune to background/hidden WebView2 timer throttling!)
  useEffect(() => {
    if (countdownRemainingMs === null) return;
    if (countdownRemainingMs <= 0) {
      const targets = [...autoPrintTargetIdsRef.current];
      countdownDeadlineRef.current = null;
      setCountdownRemainingMs(null);
      autoPrintTargetIdsRef.current = [];
      if (targets.length > 0) {
        void runPrintDocs(targets);
      }
      return;
    }
    const timer = window.setTimeout(() => {
      const deadline = countdownDeadlineRef.current;
      if (deadline === null) {
        setCountdownRemainingMs(null);
        return;
      }
      const left = Math.max(0, deadline - Date.now());
      setCountdownRemainingMs(left);
    }, 80);
    return () => window.clearTimeout(timer);
  }, [countdownRemainingMs, runPrintDocs]);

  // Keyboard shortcuts: Esc close overlays, Ctrl+V paste, Space cancel countdown, Enter print now, ArrowLeft/Right page turn
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      const isInput = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";

      if (e.key === "Escape") {
        if (lanModalOpen) {
          setLanModalOpen(false);
          return;
        }
        if (settingsOpen) {
          setSettingsOpen(false);
          return;
        }
        if (wechatOpen) {
          setWechatOpen(false);
          return;
        }
        if (historyOpen) {
          setHistoryOpen(false);
          return;
        }
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v" && !isInput) {
        e.preventDefault();
        void handlePasteClipboard();
      } else if (e.key === " " && countdownRemainingMs !== null && !isInput) {
        e.preventDefault();
        cancelCountdown();
        pushToast("info", "已暂停自动打印，可调整参数后手动打印");
      } else if (
        e.key === "ArrowLeft" &&
        !isInput &&
        !settingsOpen &&
        !historyOpen &&
        !wechatOpen &&
        !lanModalOpen &&
        activeDocIdRef.current
      ) {
        setSheetIndex((idx) => Math.max(0, idx - 1));
      } else if (
        e.key === "ArrowRight" &&
        !isInput &&
        !settingsOpen &&
        !historyOpen &&
        !wechatOpen &&
        !lanModalOpen &&
        activeDocIdRef.current
      ) {
        const maxIdx = Math.max(0, (preview?.totalSheets ?? 1) - 1);
        setSheetIndex((idx) => Math.min(maxIdx, idx + 1));
      } else if (
        e.key === "Enter" &&
        !isInput &&
        !settingsOpen &&
        !historyOpen &&
        !wechatOpen &&
        !lanModalOpen &&
        activeDocIdRef.current &&
        !printingRef.current
      ) {
        e.preventDefault();
        void runPrintDocs([activeDocIdRef.current]);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    cancelCountdown,
    countdownRemainingMs,
    handlePasteClipboard,
    historyOpen,
    lanModalOpen,
    preview?.totalSheets,
    pushToast,
    runPrintDocs,
    settingsOpen,
    wechatOpen,
  ]);

  // Live WYSIWYG Preview renderer
  useEffect(() => {
    if (!activeDocId) {
      setPreview(null);
      return;
    }
    let cancelled = false;
    setLoadingPreview(true);
    const timer = window.setTimeout(async () => {
      try {
        const resp = await api.renderPreview(activeDocId, sheetIndex, settings);
        if (!cancelled) {
          setPreview(resp);
          if (resp.sheetIndex !== sheetIndex) {
            setSheetIndex(resp.sheetIndex);
          }
        }
      } catch (e) {
        if (!cancelled) {
          pushToast("error", `渲染预览失败: ${String(e)}`);
        }
      } finally {
        if (!cancelled) {
          setLoadingPreview(false);
        }
      }
    }, 45);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [activeDocId, sheetIndex, settings, config.previewDpi, pushToast]);

  const handleUpdateSettings = (patch: Partial<PrintSettings>) => {
    // Modifying any setting cancels active auto-print countdown to avoid surprises
    if (countdownRemainingMs !== null) {
      cancelCountdown();
    }
    setSettings((prev) => ({ ...prev, ...patch }));
  };

  const handleSelectPrinter = (name: string) => {
    const found = printers.find((p) => p.name === name);
    if (!found) return;
    const paper =
      found.paperSizes.find((ps) => ps.code === settings.paperCode) ??
      found.paperSizes.find((ps) => ps.code === found.defaultPaperCode) ??
      found.paperSizes[0];
    const nextSettings: PrintSettings = {
      ...settings,
      printerName: found.name,
      paperCode: paper?.code ?? 9,
      paperWidthMm: paper?.widthMm ?? 210,
      paperHeightMm: paper?.heightMm ?? 297,
      duplex: found.supportsDuplex ? settings.duplex : "simplex",
    };
    if (countdownRemainingMs !== null) {
      cancelCountdown();
    }
    setSettings(nextSettings);
    persistConfig({
      ...configRef.current,
      lastPrintSettings: nextSettings,
    });
  };

  const handleRemoveDoc = async (docId: string) => {
    cancelCountdown();
    await api.removeDocument(docId).catch(() => {});
    setQueue((prev) => {
      const next = prev.filter((q) => q.doc.id !== docId);
      if (activeDocId === docId) {
        setActiveDocId(next[0]?.doc.id ?? null);
        setSheetIndex(0);
      }
      return next;
    });
  };

  const handleClearAll = async () => {
    cancelCountdown();
    await api.clearDocuments().catch(() => {});
    setQueue([]);
    setActiveDocId(null);
    setPreview(null);
    setGuardBanner(null);
  };

  const handleMoveDoc = (docId: string, direction: -1 | 1) => {
    setQueue((prev) => {
      const idx = prev.findIndex((q) => q.doc.id === docId);
      const target = idx + direction;
      if (idx < 0 || target < 0 || target >= prev.length) return prev;
      const next = [...prev];
      const [moved] = next.splice(idx, 1);
      next.splice(target, 0, moved);
      return next;
    });
  };

  // Reset per-document page exclusions & single-page rotations whenever switching active document
  useEffect(() => {
    setSettings((prev) =>
      prev.excludedPages.length > 0 ||
      Object.keys(prev.perPageRotations).length > 0
        ? { ...prev, excludedPages: [], perPageRotations: {} }
        : prev
    );
  }, [activeDocId]);

  const handleMergeAll = async (mode: "id_card" | "invoice" | "merge") => {
    if (queue.length < 2) return;
    cancelCountdown();
    setLoadingFiles(true);
    try {
      const ids = queue.map((q) => q.doc.id);
      const title =
        mode === "invoice"
          ? `电子发票2合1 (${queue.length}张)`
          : mode === "id_card"
          ? `证件2合1拼版 (${queue.length}张)`
          : `合并文档 (${queue.length}份)`;
      const merged = await api.mergeDocuments(ids, title);
      // Remove superseded individual docs from backend
      for (const oldId of ids) {
        api.removeDocument(oldId).catch(() => {});
      }
      setQueue([{ doc: merged, status: "ready" }]);
      setActiveDocId(merged.id);
      setSheetIndex(0);
      if (mode === "invoice") {
        setSettings((prev) => ({
          ...prev,
          nUp: "two",
          orientation: "portrait",
          scaleMode: "fit",
          marginPreset: "narrow",
          invoiceCutLine: true,
          pageRange: "",
          excludedPages: [],
          perPageRotations: {},
        }));
        pushToast("success", "已合成「电子发票一纸两票」并自动添加居中裁剪虚线");
      } else if (mode === "id_card") {
        setSettings((prev) => ({
          ...prev,
          nUp: "two",
          orientation: "portrait",
          scaleMode: "fit",
          invoiceCutLine: false,
          pageRange: "",
          excludedPages: [],
          perPageRotations: {},
        }));
        pushToast("success", "已将全部图片合并为「证件 2合1」拼版，请确认预览后打印");
      } else {
        pushToast("success", `已合并为一份 ${merged.pageCount} 页文档`);
      }
    } catch (e) {
      pushToast("error", `合并文档失败: ${String(e)}`);
    } finally {
      setLoadingFiles(false);
    }
  };

  const handleLoadTestPage = async () => {
    closeAllOverlays();
    cancelCountdown();
    setLoadingFiles(true);
    try {
      const pName = selectedPrinter?.name ?? "默认打印机";
      const doc = await api.loadTestPage(pName);
      setQueue((prev) => [...prev, { doc, status: "ready" }]);
      setActiveDocId(doc.id);
      setSheetIndex(0);
      pushToast("success", "已生成打印机校准测试页，可检查边框、字体与色彩后打印");
    } catch (e) {
      pushToast("error", `生成测试页失败: ${String(e)}`);
    } finally {
      setLoadingFiles(false);
    }
  };

  const handlePickFiles = async () => {
    const picked = await api.pickFilesDialog();
    if (picked.length > 0) {
      await ingestPaths(picked);
    }
  };

  const handleEnterMiniMode = async () => {
    setMiniMode(true);
    await api.setMiniMode(true, config.miniAlwaysOnTop).catch(() => {});
  };

  const handleExitMiniMode = async () => {
    setMiniMode(false);
    await api.setMiniMode(false, false).catch(() => {});
  };

  const handleToggleContextMenu = async (enabled: boolean) => {
    try {
      const registered = await api.setContextMenu(enabled);
      setCapabilities((prev) =>
        prev ? { ...prev, contextMenuRegistered: registered } : prev
      );
      pushToast(
        "success",
        registered ? "已添加到 Windows 文件右键菜单" : "已从右键菜单移除"
      );
    } catch (e) {
      pushToast("error", `修改右键菜单失败: ${String(e)}`);
    }
  };

  const handleToggleFloatingBall = async () => {
    const next = !config.floatingBallEnabled;
    try {
      const actual = await api.setFloatingBall(next, false);
      setConfig((prev) => ({ ...prev, floatingBallEnabled: actual }));
      pushToast(
        "info",
        actual
          ? "桌面悬浮球已开启！可直接把微信文件拖到悬浮球上打印"
          : "已隐藏桌面悬浮球"
      );
    } catch (e) {
      pushToast("error", `切换悬浮球失败: ${String(e)}`);
    }
  };

  const handleToggleAlwaysOnTop = async () => {
    const next = !config.alwaysOnTop;
    try {
      const actual = await api.setAlwaysOnTop(next);
      setConfig((prev) => ({ ...prev, alwaysOnTop: actual }));
      pushToast(
        "info",
        actual ? "已开启强制前台：窗口将始终置顶于最前面" : "已关闭窗口强制前台置顶"
      );
    } catch (e) {
      pushToast("error", `切换强制前台失败: ${String(e)}`);
    }
  };

  const handleToggleLaunchOnStartup = async (enabled: boolean) => {
    try {
      const actual = await api.toggleLaunchOnStartup(enabled);
      setCapabilities((prev) =>
        prev ? { ...prev, launchOnStartup: actual } : prev
      );
      pushToast("success", actual ? "已开启开机自动启动" : "已关闭开机自动启动");
    } catch (e) {
      pushToast("error", `修改开机启动失败: ${String(e)}`);
    }
  };

  const handleResetConfig = async () => {
    try {
      const fresh = await api.resetConfig();
      setConfig(fresh);
      setSettings((prev) => ({
        ...DEFAULT_SETTINGS,
        printerName: prev.printerName,
        paperCode: prev.paperCode,
        paperWidthMm: prev.paperWidthMm,
        paperHeightMm: prev.paperHeightMm,
      }));
      pushToast("success", "已恢复全部默认设置");
    } catch (e) {
      pushToast("error", `恢复默认设置失败: ${String(e)}`);
    }
  };

  if (miniMode) {
    return (
      <MiniWindow
        printer={selectedPrinter}
        autoPrintEnabled={config.autoPrintEnabled}
        isDraggingOver={isDraggingOver}
        activeDoc={activeItem?.doc ?? null}
        preview={preview}
        sheetIndex={sheetIndex}
        printing={printing}
        justFinished={miniJustFinished}
        countdownRemainingMs={countdownRemainingMs}
        wechatCustomDir={config.wechatCustomDir}
        onExitMiniMode={handleExitMiniMode}
        onPickFiles={handlePickFiles}
        onChangeSheet={setSheetIndex}
        onClearActive={() => {
          if (activeDocId) void handleRemoveDoc(activeDocId);
        }}
        onCancelCountdown={cancelCountdown}
        onPrintNow={() => {
          if (activeDocId) void runPrintDocs([activeDocId]);
        }}
        onPreviewWeChatFile={(path) => {
          void ingestPaths([path], { skipAutoPrint: true, silentBackground: true });
        }}
        onQuickPrintWeChatFile={(path) => {
          void ingestPaths([path], { forcePrintNow: true, silentBackground: true });
        }}
      />
    );
  }

  return (
    <div className="h-screen w-screen apple-tahoe-canvas flex flex-col overflow-hidden">
      <TopBar
        printers={printers}
        selectedPrinter={selectedPrinter}
        onSelectPrinter={handleSelectPrinter}
        onRefreshPrinters={refreshPrinters}
        refreshingPrinters={refreshingPrinters}
        config={config}
        onToggleAutoPrint={() => {
          const next = !config.autoPrintEnabled;
          if (!next) cancelCountdown();
          persistConfig({ ...config, autoPrintEnabled: next });
          pushToast(
            "info",
            next
              ? `已开启自动打印（预览 ${config.autoPrintCountdownSecs} 秒后自动出纸）`
              : "已切换为手动确认打印模式"
          );
        }}
        onToggleAlwaysOnTop={() => {
          void handleToggleAlwaysOnTop();
        }}
        onToggleFloatingBall={() => {
          void handleToggleFloatingBall();
        }}
        onOpenWeChat={() => {
          setWechatHasUnread(false);
          setWechatOpen(true);
        }}
        wechatHasUnread={wechatHasUnread}
        onOpenLanTransfer={() => setLanModalOpen(true)}
        lanRunning={lanRunning}
        onOpenHistory={() => setHistoryOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
        onEnterMiniMode={() => {
          void handleEnterMiniMode();
        }}
        historyCount={history.length}
      />

      {/* Ant Design 24-Column Adaptive Grid + Fluent 16px (gap-4 / px-4 pb-4) Spatial System */}
      <main className="flex-1 min-h-0 px-4 pb-4 grid grid-cols-24 gap-4 overflow-hidden">
        {queue.length === 0 ? (
          <DropStage
            isDraggingOver={isDraggingOver}
            autoPrintEnabled={config.autoPrintEnabled}
            countdownSecs={config.autoPrintCountdownSecs}
            loading={loadingFiles}
            onPickFiles={handlePickFiles}
            onPasteClipboard={handlePasteClipboard}
            onOpenWeChat={() => {
              setWechatHasUnread(false);
              setWechatOpen(true);
            }}
            onOpenLanTransfer={() => setLanModalOpen(true)}
          />
        ) : (
          <>
            <FileQueuePanel
              items={queue}
              activeDocId={activeDocId}
              onSelect={(id) => {
                setActiveDocId(id);
                setSheetIndex(0);
              }}
              onRemove={handleRemoveDoc}
              onMove={handleMoveDoc}
              onClearAll={handleClearAll}
              onAddFiles={handlePickFiles}
              onPasteClipboard={handlePasteClipboard}
              onMergeAll={handleMergeAll}
            />

            {activeItem && (
              <PaperPreview
                doc={activeItem.doc}
                preview={preview}
                loadingPreview={loadingPreview}
                sheetIndex={sheetIndex}
                settings={settings}
                onChangeSheet={setSheetIndex}
                onRotate90={() =>
                  handleUpdateSettings({
                    extraRotationDeg: (settings.extraRotationDeg + 90) % 360,
                  })
                }
                onUpdateSettings={handleUpdateSettings}
                onApplyInvoiceMode={() => {
                  handleUpdateSettings({
                    nUp: "two",
                    orientation: "portrait",
                    scaleMode: "fit",
                    marginPreset: "narrow",
                    invoiceCutLine: true,
                    colorMode: "color",
                  });
                  pushToast("success", "已切换为 A4 电子发票一纸两票 + 裁剪虚线模式");
                }}
                countdownRemainingMs={countdownRemainingMs}
                countdownTotalMs={countdownTotalMs}
                onCancelCountdown={cancelCountdown}
                onPrintNow={() => {
                  const targets =
                    autoPrintTargetIdsRef.current.length > 0
                      ? [...autoPrintTargetIdsRef.current]
                      : [activeItem.doc.id];
                  void runPrintDocs(targets);
                }}
                guardBanner={guardBanner}
                isDraggingOver={isDraggingOver}
                defaultShowMarginGuide={config.showMarginGuide}
              />
            )}

            <ControlDock
              settings={settings}
              printer={selectedPrinter}
              queueCount={queue.length}
              totalSheets={preview?.totalSheets ?? activeItem?.doc.pageCount ?? 1}
              activePageCount={
                preview?.selectedPageCount ??
                Math.max(
                  1,
                  (activeItem?.doc.pageCount ?? 1) - settings.excludedPages.length
                )
              }
              printing={printing}
              progress={progress}
              pageRangeError={preview?.pageRangeError}
              onUpdateSettings={handleUpdateSettings}
              onPrintCurrent={() => {
                if (activeDocId) void runPrintDocs([activeDocId]);
              }}
              onPrintAll={() => void runPrintDocs(queue.map((q) => q.doc.id))}
              onCancelPrint={() => {
                api.cancelActivePrint().catch(() => {});
              }}
            />
          </>
        )}
      </main>

      {/* Modals & Drawers */}
      <LanTransferModal
        open={lanModalOpen}
        onClose={() => setLanModalOpen(false)}
        onStatusChange={setLanRunning}
      />

      <WeChatDrawer
        open={wechatOpen}
        config={config}
        onClose={() => setWechatOpen(false)}
        onUpdateConfig={(patch) => persistConfig({ ...config, ...patch })}
        onPreviewFile={(path) => {
          void ingestPaths([path], { skipAutoPrint: true });
        }}
        onQuickPrintFile={(path) => {
          void ingestPaths([path], { forcePrintNow: true });
        }}
        onOpenFloatingBall={() => {
          void handleToggleFloatingBall();
        }}
      />

      <HistoryDrawer
        open={historyOpen}
        entries={history}
        onClose={() => setHistoryOpen(false)}
        onReprint={(entry) => {
          setHistoryOpen(false);
          void ingestPaths([entry.sourcePath]);
        }}
        onClear={async () => {
          await api.clearHistory().catch(() => {});
          setHistory([]);
          pushToast("info", "已清空打印历史");
        }}
      />

      <SettingsModal
        open={settingsOpen}
        config={config}
        printers={printers}
        capabilities={capabilities}
        onClose={() => setSettingsOpen(false)}
        onUpdateConfig={(patch) => persistConfig({ ...configRef.current, ...patch })}
        onUpdateDefaultPrintSettings={(patch, applyNow) => {
          const nextDefaults: PrintSettings = {
            ...configRef.current.lastPrintSettings,
            ...patch,
          };
          persistConfig({
            ...configRef.current,
            lastPrintSettings: nextDefaults,
          });
          if (applyNow) {
            settingsRef.current = nextDefaults;
            setSettings(nextDefaults);
            pushToast("success", "默认打印规格已保存并应用到当前预览");
          }
        }}
        onResetConfig={handleResetConfig}
        onPickHotFolder={async () => {
          const folder = await api.pickFolderDialog();
          if (folder) {
            persistConfig({
              ...configRef.current,
              hotFolderPath: folder,
              hotFolderEnabled: true,
            });
            pushToast("success", `热文件夹已启用: ${folder}`);
          }
        }}
        onPickWeChatDir={async () => {
          const folder = await api.pickFolderDialog();
          if (folder) {
            persistConfig({
              ...configRef.current,
              wechatCustomDir: folder,
            });
            pushToast("success", `已指定微信文件目录: ${folder}`);
          }
        }}
        onToggleContextMenu={handleToggleContextMenu}
        onToggleLaunchOnStartup={handleToggleLaunchOnStartup}
        onRelaunchAsAdmin={async () => {
          try {
            await api.relaunchAsAdmin();
          } catch (e) {
            pushToast("error", String(e));
          }
        }}
        onOpenConfigDir={() => {
          api.openConfigDir().catch((e) => pushToast("error", String(e)));
        }}
        onLoadTestPage={handleLoadTestPage}
      />

      {/* Apple Liquid Glass Floating Toast (top-center pill so it never covers bottom preview controls) */}
      <div className="fixed top-[70px] left-1/2 -translate-x-1/2 z-50 flex flex-col gap-2 pointer-events-none">
        {toasts.map((t) => (
          <div
            key={t.id}
            className="pointer-events-auto px-4 py-2.5 rounded-full bg-[#1D1D1F]/88 backdrop-blur-xl text-white text-[13px] font-medium shadow-[0_12px_32px_rgba(0,0,0,0.22)] flex items-center gap-2.5 max-w-md"
          >
            {t.kind === "success" && (
              <CheckCircle2 className="w-4 h-4 text-[#34C759] shrink-0" />
            )}
            {t.kind === "error" && (
              <AlertCircle className="w-4 h-4 text-[#FF453A] shrink-0" />
            )}
            {t.kind === "info" && (
              <Info className="w-4 h-4 text-[#0A84FF] shrink-0" />
            )}
            <span className="leading-snug">{t.text}</span>
            <button
              type="button"
              onClick={() =>
                setToasts((prev) => prev.filter((item) => item.id !== t.id))
              }
              className="ml-1 opacity-70 hover:opacity-100 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
