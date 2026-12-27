import React, { useState, useRef, useEffect } from "react";
import {
  Zap,
  History,
  Settings,
  Minimize2,
  RefreshCw,
  ChevronDown,
  Check,
  AlertTriangle,
  WifiOff,
  FolderSync,
  Pin,
  PinOff,
  MessageCircle,
  CircleDot,
  Smartphone,
} from "lucide-react";
import { GlassButton } from "@/components/liquid-glass";
import type { AppConfig, PrinterInfo, PrinterSeverity } from "../types";

interface TopBarProps {
  printers: PrinterInfo[];
  selectedPrinter: PrinterInfo | null;
  onSelectPrinter: (name: string) => void;
  onRefreshPrinters: () => void;
  refreshingPrinters: boolean;
  config: AppConfig;
  onToggleAutoPrint: () => void;
  onToggleAlwaysOnTop: () => void;
  onToggleFloatingBall: () => void;
  onOpenWeChat: () => void;
  wechatHasUnread: boolean;
  onOpenLanTransfer: () => void;
  lanRunning: boolean;
  onOpenHistory: () => void;
  onOpenSettings: () => void;
  onEnterMiniMode: () => void;
  historyCount: number;
}

function severityDotClass(sev?: PrinterSeverity): string {
  switch (sev) {
    case "ready":
      return "bg-[#34C759]";
    case "busy":
      return "bg-[#007AFF] animate-pulse";
    case "warning":
      return "bg-[#FF9500]";
    case "error":
      return "bg-[#FF3B30]";
    case "offline":
    default:
      return "bg-[#8E8E93]";
  }
}

export const TopBar: React.FC<TopBarProps> = ({
  printers,
  selectedPrinter,
  onSelectPrinter,
  onRefreshPrinters,
  refreshingPrinters,
  config,
  onToggleAutoPrint,
  onToggleAlwaysOnTop,
  onToggleFloatingBall,
  onOpenWeChat,
  wechatHasUnread,
  onOpenLanTransfer,
  lanRunning,
  onOpenHistory,
  onOpenSettings,
  onEnterMiniMode,
  historyCount,
}) => {
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setDropdownOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setDropdownOpen(false);
    };
    document.addEventListener("mousedown", onDocClick);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  return (
    /* Fluent 2 4px ramp: h-16 (64px), px-4 (16px), gap-3 (12px); Liquid Glass layout rule: 40px (md) uniform row, >= 8px (gap-2) between glass controls */
    <header className="h-16 px-4 flex items-center justify-between gap-3 shrink-0 z-30">
      {/* Apple HIG Brand Lockup with New App Icon */}
      <div className="flex items-center gap-2.5 min-w-0">
        <div
          className="w-10 h-10 rounded-[12px] flex items-center justify-center shrink-0 bg-white/85 border border-white/95 p-1"
          style={{
            boxShadow:
              "0 4px 12px rgba(15,23,42,0.12), inset 0 1px 0 rgba(255,255,255,0.95)",
          }}
        >
          <img
            src="/app-icon.png"
            alt="CopyTool"
            className="w-full h-full object-contain select-none"
            draggable={false}
          />
        </div>
        <div className="leading-tight hidden sm:block">
          <div className="text-[16px] font-semibold tracking-[-0.02em] text-[#1D1D1F]">
            CopyTool
          </div>
          <div className="text-[11px] text-[#86868B]">极速智能打印</div>
        </div>
      </div>

      {/* Center: Apple Liquid Glass Printer Picker (40px row) */}
      <div className="relative flex-1 max-w-md" ref={menuRef}>
        <GlassButton
          size="md"
          material="clear"
          pull={false}
          onClick={() => setDropdownOpen((o) => !o)}
          className="w-full px-4 text-[#1D1D1F] [&>span:last-child]:w-full"
        >
          <span className="flex items-center justify-between gap-2 w-full min-w-0">
            <span className="flex items-center gap-2 min-w-0">
              <span
                className={`w-2.5 h-2.5 rounded-full shrink-0 ${severityDotClass(
                  selectedPrinter?.severity
                )}`}
              />
              <span className="truncate text-[13.5px] font-medium">
                {selectedPrinter ? selectedPrinter.name : "未检测到打印机"}
              </span>
              {selectedPrinter && (
                <span className="text-[11px] px-2 py-0.5 rounded-full bg-[#34C759]/14 text-[#1E8E3E] font-medium shrink-0 hidden md:inline">
                  {selectedPrinter.statusText}
                </span>
              )}
            </span>
            <ChevronDown
              className={`w-4 h-4 text-[#86868B] shrink-0 transition-transform ${
                dropdownOpen ? "rotate-180" : ""
              }`}
            />
          </span>
        </GlassButton>

        {dropdownOpen && (
          <div className="absolute left-0 right-0 mt-2 rounded-[20px] bg-white/94 backdrop-blur-2xl border border-black/8 shadow-[0_18px_48px_rgba(0,0,0,0.16)] overflow-hidden z-50">
            <div className="px-4 py-3 border-b border-black/6 flex items-center justify-between">
              <span className="text-[12px] font-semibold text-[#515154]">
                打印机设备 ({printers.length})
              </span>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onRefreshPrinters();
                }}
                className="text-[12px] text-[#007AFF] hover:underline font-medium flex items-center gap-1 cursor-pointer"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${refreshingPrinters ? "animate-spin" : ""}`}
                />
                刷新
              </button>
            </div>
            <div className="max-h-64 overflow-y-auto p-2 space-y-1">
              {printers.length === 0 ? (
                <div className="p-4 text-center text-xs text-[#86868B]">
                  未发现可用打印机，请先在系统设置中添加。
                </div>
              ) : (
                printers.map((p) => {
                  const active = selectedPrinter?.name === p.name;
                  return (
                    <button
                      key={p.name}
                      type="button"
                      onClick={() => {
                        onSelectPrinter(p.name);
                        setDropdownOpen(false);
                      }}
                      className={`w-full px-3 py-2.5 rounded-[14px] flex items-center justify-between gap-3 text-left transition-colors cursor-pointer ${
                        active
                          ? "bg-[#007AFF]/10 text-[#007AFF]"
                          : "hover:bg-black/4 text-[#1D1D1F]"
                      }`}
                    >
                      <div className="flex items-start gap-2.5 min-w-0">
                        <span
                          className={`mt-1.5 w-2.5 h-2.5 rounded-full shrink-0 ${severityDotClass(
                            p.severity
                          )}`}
                        />
                        <div className="min-w-0">
                          <div className="text-[13px] font-medium truncate flex items-center gap-1.5">
                            <span className="truncate">{p.name}</span>
                            {p.isDefault && (
                              <span className="text-[10.5px] px-1.5 py-0.2 rounded-full bg-[#007AFF]/12 text-[#007AFF] shrink-0">
                                默认
                              </span>
                            )}
                            {p.isVirtual && (
                              <span className="text-[10.5px] px-1.5 py-0.2 rounded-full bg-black/6 text-[#515154] shrink-0">
                                虚拟
                              </span>
                            )}
                          </div>
                          <div className="text-[11px] text-[#86868B] flex items-center gap-1.5 mt-0.5">
                            {p.severity === "offline" && <WifiOff className="w-3 h-3" />}
                            {(p.severity === "error" || p.severity === "warning") && (
                              <AlertTriangle className="w-3 h-3 text-[#FF9500]" />
                            )}
                            <span className="truncate">{p.statusText}</span>
                            <span>·</span>
                            <span>{p.supportsColor ? "彩色" : "黑白"}</span>
                            {p.supportsDuplex && (
                              <>
                                <span>·</span>
                                <span>支持双面</span>
                              </>
                            )}
                          </div>
                        </div>
                      </div>
                      {active && <Check className="w-4 h-4 shrink-0 text-[#007AFF]" />}
                    </button>
                  );
                })
              )}
            </div>
          </div>
        )}
      </div>

      {/* Right: Uniform 40px (size="md") Liquid Glass Controls with strict 8px (gap-2) separation */}
      <div className="flex items-center gap-2 shrink-0">
        {config.hotFolderEnabled && config.hotFolderPath && (
          <GlassButton
            size="md"
            material="tinted"
            pull={false}
            iconPosition="start"
            onClick={onOpenSettings}
            title={`热文件夹监控中: ${config.hotFolderPath}`}
            className="bg-[#34C759]/90 text-white px-3.5"
            icon={<FolderSync className="animate-pulse" />}
          >
            <span className="hidden xl:inline">热文件夹</span>
          </GlassButton>
        )}

        <GlassButton
          size="md"
          material={config.wechatWatchEnabled || wechatHasUnread ? "tinted" : "clear"}
          pull={false}
          iconPosition="start"
          onClick={onOpenWeChat}
          title="微信文件快捷打印"
          className={
            config.wechatWatchEnabled || wechatHasUnread
              ? "bg-[#34C759] text-white px-4"
              : "px-4 text-[#1D1D1F]"
          }
          icon={<MessageCircle />}
        >
          <span className="hidden lg:inline">微信</span>
        </GlassButton>

        <GlassButton
          size="md"
          material={config.floatingBallEnabled ? "tinted" : "clear"}
          pull={false}
          iconPosition="start"
          onClick={onToggleFloatingBall}
          title={config.floatingBallEnabled ? "隐藏桌面悬浮球" : "开启桌面悬浮球"}
          className={
            config.floatingBallEnabled
              ? "bg-[#007AFF] text-white px-4"
              : "px-4 text-[#1D1D1F]"
          }
          icon={<CircleDot />}
        >
          <span className="hidden md:inline">悬浮球</span>
        </GlassButton>

        <GlassButton
          size="md"
          material={config.autoPrintEnabled ? "tinted" : "clear"}
          pull={false}
          iconPosition="start"
          onClick={onToggleAutoPrint}
          title={
            config.autoPrintEnabled
              ? `已开启自动打印（${config.autoPrintCountdownSecs}秒倒计时）`
              : "手动确认打印模式"
          }
          className={
            config.autoPrintEnabled
              ? "bg-[#007AFF] text-white px-4"
              : "px-4 text-[#1D1D1F]"
          }
          icon={<Zap className={config.autoPrintEnabled ? "fill-current" : ""} />}
        >
          {config.autoPrintEnabled
            ? `自动 ${config.autoPrintCountdownSecs}s`
            : "手动"}
        </GlassButton>

        <GlassButton
          size="md"
          material={lanRunning ? "tinted" : "clear"}
          pull={false}
          onClick={onOpenLanTransfer}
          aria-label="手机扫码传图"
          title="手机扫码隔空传文件打印（同一 Wi-Fi）"
          className={
            lanRunning
              ? "bg-[#34C759] text-white px-3"
              : "px-3 text-[#1D1D1F]"
          }
          icon={<Smartphone />}
        />

        <GlassButton
          size="md"
          material={config.alwaysOnTop ? "tinted" : "clear"}
          pull={false}
          onClick={onToggleAlwaysOnTop}
          aria-label="窗口置顶"
          title={config.alwaysOnTop ? "取消强制前台置顶" : "窗口强制前台置顶"}
          className={
            config.alwaysOnTop
              ? "bg-[#5856D6] text-white px-3"
              : "px-3 text-[#1D1D1F]"
          }
          icon={config.alwaysOnTop ? <Pin /> : <PinOff />}
        />

        <GlassButton
          size="md"
          material="clear"
          pull={false}
          onClick={onEnterMiniMode}
          aria-label="小窗模式"
          title="小窗模式（支持快捷预览微信文件）"
          className="px-3 text-[#1D1D1F]"
          icon={<Minimize2 />}
        />

        <GlassButton
          size="md"
          material="clear"
          pull={false}
          onClick={onOpenHistory}
          aria-label="打印历史"
          title={`打印历史 (${historyCount})`}
          className="px-3 text-[#1D1D1F]"
          icon={<History />}
        />

        <GlassButton
          size="md"
          material="clear"
          pull={false}
          onClick={onOpenSettings}
          aria-label="设置中心"
          title="设置中心"
          className="px-3 text-[#1D1D1F]"
          icon={<Settings />}
        />
      </div>
    </header>
  );
};
