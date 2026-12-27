import React, { useEffect, useState, useCallback } from "react";
import {
  X,
  MessageCircle,
  RefreshCw,
  Printer,
  Eye,
  FolderOpen,
  CheckCircle2,
  AlertCircle,
  Sparkles,
  FileText,
  Image as ImageIcon,
  FileSpreadsheet,
} from "lucide-react";
import { Switch } from "@/components/liquid-glass/controls/Switch";
import { api } from "../api";
import type { AppConfig, WeChatFileEntry, WeChatStatus } from "../types";

interface WeChatDrawerProps {
  open: boolean;
  config: AppConfig;
  onClose: () => void;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onPreviewFile: (path: string) => void;
  onQuickPrintFile: (path: string) => void;
  onOpenFloatingBall: () => void;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatRelativeTime(iso: string): string {
  try {
    const diffMs = Date.now() - new Date(iso).getTime();
    const mins = Math.floor(diffMs / 60000);
    if (mins < 1) return "刚刚";
    if (mins < 60) return `${mins} 分钟前`;
    const hours = Math.floor(mins / 60);
    if (hours < 24) return `${hours} 小时前`;
    const d = new Date(iso);
    return d.toLocaleDateString("zh-CN", { month: "2-digit", day: "2-digit" });
  } catch {
    return "";
  }
}

function extIcon(ext: string) {
  if (["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff"].includes(ext)) {
    return ImageIcon;
  }
  if (["xls", "xlsx", "et", "csv"].includes(ext)) {
    return FileSpreadsheet;
  }
  return FileText;
}

export const WeChatDrawer: React.FC<WeChatDrawerProps> = ({
  open,
  config,
  onClose,
  onUpdateConfig,
  onPreviewFile,
  onQuickPrintFile,
  onOpenFloatingBall,
}) => {
  const [status, setStatus] = useState<WeChatStatus | null>(null);
  const [files, setFiles] = useState<WeChatFileEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const [st, list] = await Promise.all([
        api.getWeChatStatus(),
        api.listRecentWeChatFiles(24),
      ]);
      setStatus(st);
      setFiles(list);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (open) {
      void refresh();
    }
  }, [open, config.wechatCustomDir, refresh]);

  if (!open) return null;

  const detectedCount = status?.detectedDirs.length ?? 0;

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 flex justify-end bg-[#E9EFF8]/60 backdrop-blur-md"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-lg h-full apple-tahoe-canvas border-l border-white/85 shadow-2xl flex flex-col"
      >
        {/* Header */}
        <div className="px-5 py-4 border-b border-black/[0.06] bg-white/55 backdrop-blur-xl flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-full bg-[#34C759]/15 text-[#1E8E3E] flex items-center justify-center">
              <MessageCircle className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-[17px] font-semibold text-[#1D1D1F]">
                微信文件快捷打印
              </h2>
              <p className="text-[12px] text-[#86868B]">
                自动兼容微信 4.0 与微信 3.x 文件目录
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void refresh()}
              aria-label="刷新"
              title="刷新微信列表"
              className="w-8 h-8 rounded-full apple-glass-btn text-[#515154] flex items-center justify-center cursor-pointer"
            >
              <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
            </button>
            <button
              type="button"
              onClick={onClose}
              aria-label="关闭"
              title="关闭 (Esc)"
              className="w-8 h-8 rounded-full apple-glass-btn text-[#515154] flex items-center justify-center cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* WeChat Detection & Cleanly Aligned Switch Controls */}
        <div className="p-4 space-y-3 border-b border-black/[0.06]">
          <div className="flex items-center justify-between gap-2 text-[12px]">
            {detectedCount > 0 ? (
              <span className="text-[#1E8E3E] font-medium flex items-center gap-1.5 min-w-0">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                <span className="truncate" title={status?.detectedDirs.join("\n")}>
                  已识别 {detectedCount} 个微信文件目录
                </span>
              </span>
            ) : (
              <span className="text-[#FF9500] font-medium flex items-center gap-1.5">
                <AlertCircle className="w-4 h-4 shrink-0" />
                未自动检测到微信目录，请手动指定
              </span>
            )}
            <button
              type="button"
              onClick={async () => {
                const dir = await api.pickFolderDialog();
                if (dir) {
                  onUpdateConfig({ wechatCustomDir: dir });
                }
              }}
              className="h-8 px-3 rounded-full apple-glass-btn text-[12px] font-medium text-[#1D1D1F] flex items-center gap-1.5 shrink-0 cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5 text-[#515154]" />
              指定目录
            </button>
          </div>

          <div className="rounded-[18px] apple-glass-card p-3.5 divide-y divide-black/[0.06]">
            <div className="flex items-center justify-between gap-4 pb-3 first:pt-0 last:pb-0">
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-[#1D1D1F]">
                  实时监听微信新收到的文件
                </div>
                <div className="text-[11.5px] text-[#86868B] mt-0.5">
                  微信聊天点击下载文件时自动捕捉到 CopyTool
                </div>
              </div>
              <Switch
                size="sm"
                theme="light"
                color="#34C759"
                label=""
                lensScale={1.14}
                refraction={8}
                knobBounce={0.14}
                checked={config.wechatWatchEnabled}
                onChange={(v) => onUpdateConfig({ wechatWatchEnabled: v })}
              />
            </div>

            {config.wechatWatchEnabled && (
              <div className="flex items-center justify-between gap-4 pt-3">
                <div className="min-w-0">
                  <div className="text-[13px] font-medium text-[#1D1D1F]">
                    收到微信文件后自动预览 / 打印
                  </div>
                  <div className="text-[11.5px] text-[#86868B] mt-0.5">
                    关闭时仅亮绿灯提醒，防止群文件误打
                  </div>
                </div>
                <Switch
                  size="sm"
                  theme="light"
                  color="#007AFF"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={config.wechatAutoPrint}
                  onChange={(v) => onUpdateConfig({ wechatAutoPrint: v })}
                />
              </div>
            )}
          </div>

          <div className="rounded-[14px] bg-[#34C759]/12 border border-[#34C759]/20 px-3.5 py-2.5 text-[11.5px] text-[#17692E] flex items-center justify-between gap-3">
            <span className="leading-snug flex items-start gap-1.5">
              <Sparkles className="w-3.5 h-3.5 shrink-0 mt-0.5 text-[#34C759]" />
              微信文件可直接拖到桌面悬浮球，或在「小窗模式」中直接预览打印！
            </span>
            {!config.floatingBallEnabled && (
              <button
                type="button"
                onClick={onOpenFloatingBall}
                className="h-7 px-3 rounded-full apple-glass-btn-green text-white text-[11.5px] font-semibold shrink-0 cursor-pointer"
              >
                开启悬浮球
              </button>
            )}
          </div>
        </div>

        {/* Atlassian 8px item stack */}
        <div className="flex-1 overflow-y-auto p-4 space-y-2">
          <div className="px-1 text-[12px] font-semibold text-[#86868B]">
            最近收到的可打印微信文件 ({files.length})
          </div>

          {files.length === 0 ? (
            <div className="py-16 text-center text-[#86868B]">
              <MessageCircle className="w-10 h-10 mx-auto mb-3 opacity-30" />
              <div className="text-sm font-medium text-[#515154]">
                暂未发现微信接收的文档
              </div>
              <div className="text-xs mt-1 max-w-xs mx-auto">
                在电脑微信中接收并点击下载 PDF、Word、Excel 或图片后，这里会立即显示
              </div>
            </div>
          ) : (
            files.map((f) => {
              const Icon = extIcon(f.ext);
              return (
                <div
                  key={f.path}
                  className="rounded-[16px] apple-glass-card hover:shadow-md p-3 flex items-center justify-between gap-3 transition-all"
                >
                  <div
                    onClick={() => {
                      onPreviewFile(f.path);
                      onClose();
                    }}
                    className="flex items-center gap-3 min-w-0 flex-1 cursor-pointer"
                  >
                    <div className="w-9 h-9 rounded-[12px] bg-[#34C759]/14 text-[#1E8E3E] flex items-center justify-center shrink-0">
                      <Icon className="w-4 h-4" />
                    </div>
                    <div className="min-w-0 flex-1 flex flex-col gap-1">
                      <div
                        className="text-[13px] font-medium text-[#1D1D1F] truncate"
                        title={f.fileName}
                      >
                        {f.fileName}
                      </div>
                      <div className="text-[11px] text-[#86868B] flex items-center gap-1.5">
                        <span className="uppercase font-medium px-1.5 py-0.2 rounded-full bg-black/[0.05]">
                          {f.ext}
                        </span>
                        <span>{formatSize(f.sizeBytes)}</span>
                        <span>·</span>
                        <span>{formatRelativeTime(f.modifiedAt)}</span>
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      type="button"
                      onClick={() => {
                        onPreviewFile(f.path);
                        onClose();
                      }}
                      className="h-8 px-3 rounded-full apple-glass-btn text-[#1D1D1F] hover:text-[#007AFF] text-[12px] font-medium flex items-center gap-1.5 cursor-pointer"
                    >
                      <Eye className="w-3.5 h-3.5" />
                      预览
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        onQuickPrintFile(f.path);
                        onClose();
                      }}
                      className="h-8 px-3 rounded-full apple-glass-btn-blue text-white text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer"
                    >
                      <Printer className="w-3.5 h-3.5" />
                      速打
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
