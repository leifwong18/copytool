import React from "react";
import {
  UploadCloud,
  ClipboardPaste,
  FolderOpen,
  MessageCircle,
  Smartphone,
} from "lucide-react";
import { GlassButton } from "@/components/liquid-glass";

interface DropStageProps {
  isDraggingOver: boolean;
  autoPrintEnabled: boolean;
  countdownSecs: number;
  loading: boolean;
  onPickFiles: () => void;
  onPasteClipboard: () => void;
  onOpenWeChat: () => void;
  onOpenLanTransfer: () => void;
}

export const DropStage: React.FC<DropStageProps> = ({
  isDraggingOver,
  autoPrintEnabled,
  countdownSecs,
  loading,
  onPickFiles,
  onPasteClipboard,
  onOpenWeChat,
  onOpenLanTransfer,
}) => {
  return (
    /* Ant Design 24-column centered adaptive placement; uses pure CSS .apple-panel so closing modals never leaves WebGL backdrop ghosts */
    <div className="col-span-24 md:col-start-2 md:col-span-22 lg:col-start-4 lg:col-span-18 xl:col-start-5 xl:col-span-16 flex items-center justify-center">
      <div
        className={`w-full rounded-[32px] apple-panel p-10 sm:p-12 text-center transition-transform duration-200 ${
          isDraggingOver ? "scale-[1.015] drag-active-ring" : ""
        }`}
      >
        <div className="max-w-lg mx-auto">
          <button
            type="button"
            onClick={onPickFiles}
            disabled={loading}
            title="点击选择文件"
            className={`w-20 h-20 mx-auto rounded-[24px] flex items-center justify-center mb-6 transition-all duration-200 cursor-pointer ${
              isDraggingOver
                ? "bg-[#007AFF] text-white scale-110 shadow-[0_12px_28px_rgba(0,122,255,0.35)]"
                : "bg-[#007AFF]/12 text-[#007AFF] hover:bg-[#007AFF]/18"
            }`}
          >
            <UploadCloud className="w-10 h-10" strokeWidth={1.7} />
          </button>

          <h1 className="text-[28px] font-semibold tracking-[-0.025em] text-[#1D1D1F] mb-2">
            {loading
              ? "正在解析文档并生成预览..."
              : isDraggingOver
              ? "松开鼠标，立即预览打印"
              : "拖放文件到此处开始打印"}
          </h1>

          <p className="text-[14px] text-[#515154] max-w-md mx-auto leading-relaxed mb-8">
            {autoPrintEnabled ? (
              <>
                已开启<span className="text-[#007AFF] font-medium">自动打印</span>
                ：拖入后实时呈现真实纸张效果，
                {countdownSecs > 0
                  ? `${countdownSecs} 秒内无取消即自动出纸`
                  : "立即自动出纸"}
                。
              </>
            ) : (
              "支持拖入单个或多个文件与文件夹，自动匹配纸张方向与防切边缩放。"
            )}
          </p>

          {/* Balanced 2×2 symmetrical Apple Liquid Glass action grid */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 max-w-[440px] mx-auto">
            <GlassButton
              size="lg"
              material="tinted"
              pull={false}
              iconPosition="start"
              disabled={loading}
              onClick={onPickFiles}
              className="w-full bg-[#007AFF] text-white"
              icon={<FolderOpen />}
            >
              选择文件
            </GlassButton>

            <GlassButton
              size="lg"
              material="tinted"
              pull={false}
              iconPosition="start"
              disabled={loading}
              onClick={onOpenWeChat}
              className="w-full bg-[#34C759] text-white"
              icon={<MessageCircle />}
            >
              微信快捷打印
            </GlassButton>

            <GlassButton
              size="lg"
              material="clear"
              pull={false}
              iconPosition="start"
              disabled={loading}
              onClick={onPasteClipboard}
              className="w-full text-[#1D1D1F]"
              icon={<ClipboardPaste />}
            >
              粘贴剪贴板 (Ctrl+V)
            </GlassButton>

            <GlassButton
              size="lg"
              material="clear"
              pull={false}
              iconPosition="start"
              disabled={loading}
              onClick={onOpenLanTransfer}
              className="w-full text-[#1D1D1F]"
              icon={<Smartphone />}
            >
              手机扫码传图
            </GlassButton>
          </div>
        </div>
      </div>
    </div>
  );
};
