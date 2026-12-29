import React, { useState } from "react";
import {
  X,
  FolderSync,
  CheckCircle2,
  AlertTriangle,
  FolderOpen,
  TestTube2,
  RotateCcw,
  ExternalLink,
  Sliders,
  Zap,
  ShieldCheck,
  ShieldAlert,
  MessageCircle,
  Monitor,
  Eye,
  Wrench,
  Check,
  Scale,
  Code2,
} from "lucide-react";
import { GlassTabs } from "@/components/liquid-glass";
import { Switch } from "@/components/liquid-glass/controls/Switch";
import { AppleGlassSelect } from "./AppleGlassSelect";
import { api } from "../api";
import type {
  AppConfig,
  ColorMode,
  DuplexMode,
  MarginPreset,
  NUpMode,
  Orientation,
  PrintQuality,
  PrintSettings,
  PrinterInfo,
  ScaleMode,
  SystemCapabilities,
} from "../types";

interface SettingsModalProps {
  open: boolean;
  config: AppConfig;
  printers: PrinterInfo[];
  capabilities: SystemCapabilities | null;
  onClose: () => void;
  onUpdateConfig: (patch: Partial<AppConfig>) => void;
  onUpdateDefaultPrintSettings: (
    patch: Partial<PrintSettings>,
    applyNow?: boolean
  ) => void;
  onResetConfig: () => void;
  onPickHotFolder: () => void;
  onPickWeChatDir: () => void;
  onToggleContextMenu: (enabled: boolean) => void;
  onToggleLaunchOnStartup: (enabled: boolean) => void;
  onRelaunchAsAdmin: () => void;
  onOpenConfigDir: () => void;
  onLoadTestPage: () => void;
}

type SettingsTab = "defaults" | "automation" | "window" | "system" | "about";

const OPEN_SOURCE_LICENSES: {
  name: string;
  license: string;
  usage: string;
  url: string;
}[] = [
  {
    name: "Tauri (v2)",
    license: "Apache-2.0 / MIT",
    usage: "桌面应用核心框架、WebView2 宿主、原生窗口与系统托盘",
    url: "https://github.com/tauri-apps/tauri",
  },
  {
    name: "tauri-plugin-dialog",
    license: "Apache-2.0 / MIT",
    usage: "原生 Windows 文件与文件夹选择对话框",
    url: "https://github.com/tauri-apps/plugins-workspace",
  },
  {
    name: "tauri-plugin-single-instance",
    license: "Apache-2.0 / MIT",
    usage: "单实例运行保护与右键菜单/命令行文件参数转发",
    url: "https://github.com/tauri-apps/plugins-workspace",
  },
  {
    name: "windows-rs",
    license: "MIT / Apache-2.0",
    usage: "Win32 GDI 打印内核、打印机枚举、注册表与窗口置顶/透明控制",
    url: "https://github.com/microsoft/windows-rs",
  },
  {
    name: "PDFium",
    license: "Apache-2.0 / BSD-3-Clause",
    usage: "Chromium 高精度 PDF 与电子发票渲染引擎",
    url: "https://pdfium.googlesource.com/pdfium",
  },
  {
    name: "pdfium-render",
    license: "MIT / Apache-2.0",
    usage: "PDFium 动态库的安全 Rust 语言绑定",
    url: "https://github.com/ajrcarey/pdfium-render",
  },
  {
    name: "Tokio",
    license: "MIT",
    usage: "异步运行时与手机局域网扫码隔空传图 HTTP 服务",
    url: "https://github.com/tokio-rs/tokio",
  },
  {
    name: "image-rs",
    license: "MIT / Apache-2.0",
    usage: "多格式图片编解码、缩放旋转、去灰底漂白与多页拼版合成",
    url: "https://github.com/image-rs/image",
  },
  {
    name: "kamadak-exif",
    license: "BSD-2-Clause",
    usage: "手机照片 EXIF 拍摄方向读取与自动扶正",
    url: "https://github.com/kamadak/exif-rs",
  },
  {
    name: "cosmic-text",
    license: "MIT / Apache-2.0",
    usage: "纯文本排版、中文混排、斜向水印与页码绘制",
    url: "https://github.com/pop-os/cosmic-text",
  },
  {
    name: "chardetng",
    license: "Apache-2.0 / MIT",
    usage: "UTF-8 / GBK / GB18030 / UTF-16 智能文本编码探测防乱码",
    url: "https://github.com/hsivonen/chardetng",
  },
  {
    name: "encoding_rs",
    license: "Apache-2.0 / MIT",
    usage: "高性能多编码文本字符集解码库",
    url: "https://github.com/hsivonen/encoding_rs",
  },
  {
    name: "zip-rs",
    license: "MIT",
    usage: "无 Office 环境下的 .docx 压缩包解析兜底",
    url: "https://github.com/zip-rs/zip2",
  },
  {
    name: "quick-xml",
    license: "MIT",
    usage: ".docx 内嵌 XML 文本内容快速提取",
    url: "https://github.com/tafia/quick-xml",
  },
  {
    name: "notify",
    license: "CC0-1.0",
    usage: "微信文件目录与热文件夹实时文件系统监听",
    url: "https://github.com/notify-rs/notify",
  },
  {
    name: "arboard",
    license: "MIT / Apache-2.0",
    usage: "系统剪贴板截图与文字内容读取",
    url: "https://github.com/1Password/arboard",
  },
  {
    name: "Serde",
    license: "MIT / Apache-2.0",
    usage: "Rust 结构体序列化与反序列化核心框架",
    url: "https://github.com/serde-rs/serde",
  },
  {
    name: "serde_json",
    license: "MIT / Apache-2.0",
    usage: "JSON 配置文件持久化与前后端 IPC 数据交换",
    url: "https://github.com/serde-rs/json",
  },
  {
    name: "anyhow",
    license: "MIT / Apache-2.0",
    usage: "统一错误处理与错误上下文链路",
    url: "https://github.com/dtolnay/anyhow",
  },
  {
    name: "tracing / tracing-subscriber",
    license: "MIT",
    usage: "结构化运行日志与诊断信息采集",
    url: "https://github.com/tokio-rs/tracing",
  },
  {
    name: "chrono",
    license: "MIT / Apache-2.0",
    usage: "打印历史与文件修改时间戳格式化",
    url: "https://github.com/chronotope/chrono",
  },
  {
    name: "uuid",
    license: "Apache-2.0 / MIT",
    usage: "文档队列与打印任务唯一标识生成",
    url: "https://github.com/uuid-rs/uuid",
  },
  {
    name: "sha2 (RustCrypto)",
    license: "MIT / Apache-2.0",
    usage: "文件 SHA-256 指纹计算与防重复打印校验",
    url: "https://github.com/RustCrypto/hashes",
  },
  {
    name: "hex",
    license: "MIT / Apache-2.0",
    usage: "SHA-256 摘要十六进制编码转换",
    url: "https://github.com/KokaKiwi/rust-hex",
  },
  {
    name: "base64",
    license: "MIT / Apache-2.0",
    usage: "纸张预览图与缩略图 Base64 编码传输",
    url: "https://github.com/marshallpierce/rust-base64",
  },
  {
    name: "directories",
    license: "MIT / Apache-2.0",
    usage: "Windows 用户配置目录与缓存路径定位",
    url: "https://github.com/dirs-dev/directories-rs",
  },
  {
    name: "React (v19)",
    license: "MIT",
    usage: "声明式组件化前端用户界面框架",
    url: "https://github.com/facebook/react",
  },
  {
    name: "TypeScript",
    license: "Apache-2.0",
    usage: "静态类型检查与前端工程开发语言",
    url: "https://github.com/microsoft/TypeScript",
  },
  {
    name: "Vite",
    license: "MIT",
    usage: "前端极速构建与模块打包工具",
    url: "https://github.com/vitejs/vite",
  },
  {
    name: "Tailwind CSS (v4)",
    license: "MIT",
    usage: "原子化响应式样式与 24 栏栅格布局体系",
    url: "https://github.com/tailwindlabs/tailwindcss",
  },
  {
    name: "Three.js",
    license: "MIT",
    usage: "WebGL 实时折射与液态玻璃着色器渲染",
    url: "https://github.com/mrdoob/three.js",
  },
  {
    name: "Liquid Glass React",
    license: "MIT",
    usage: "Apple Liquid Glass 液态玻璃交互组件设计参考与实现",
    url: "https://github.com/bilalgursen/liquid-glass",
  },
  {
    name: "@ui-sdk/core & @ui-sdk/react",
    license: "Apache-2.0",
    usage: "无障碍基础交互原语与状态机封装",
    url: "https://github.com/vercel-labs/ui",
  },
  {
    name: "Lucide Icons",
    license: "ISC",
    usage: "极简风格线性矢量图标集",
    url: "https://github.com/lucide-icons/lucide",
  },
  {
    name: "node-qrcode",
    license: "MIT",
    usage: "手机局域网扫码上传二维码本地生成",
    url: "https://github.com/soldair/node-qrcode",
  },
  {
    name: "NSIS",
    license: "zlib/libpng",
    usage: "Windows 标准安装向导与系统完整卸载封装工具",
    url: "https://sourceforge.net/projects/nsis",
  },
];

const SectionHeader: React.FC<{
  icon: React.ReactNode;
  title: string;
  subtitle?: string;
}> = ({ icon, title, subtitle }) => (
  <div className="flex items-center justify-between px-1 mb-2">
    <div className="flex items-center gap-1.5 text-[12.5px] font-semibold text-[#515154]">
      {icon}
      <span>{title}</span>
    </div>
    {subtitle && <span className="text-[11px] text-[#86868B]">{subtitle}</span>}
  </div>
);

const SettingRow: React.FC<{
  title: string;
  description: string;
  badge?: string;
  control: React.ReactNode;
}> = ({ title, description, badge, control }) => (
  /* Ant Design 24-column alignment: col-span-14/15 text + col-span-10/9 right-aligned control */
  <div className="grid grid-cols-24 items-center gap-4 py-3 first:pt-0 last:pb-0">
    <div className="col-span-14 sm:col-span-15 flex flex-col gap-0.5 min-w-0">
      <div className="text-[13px] font-medium text-[#1D1D1F] flex items-center gap-2">
        <span>{title}</span>
        {badge && (
          <span className="text-[10.5px] px-2 py-0.5 rounded-full bg-[#007AFF]/12 text-[#007AFF] font-medium">
            {badge}
          </span>
        )}
      </div>
      <div className="text-[11.5px] text-[#86868B] leading-snug">{description}</div>
    </div>
    <div className="col-span-10 sm:col-span-9 flex justify-end">{control}</div>
  </div>
);

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  config,
  printers,
  capabilities,
  onClose,
  onUpdateConfig,
  onUpdateDefaultPrintSettings,
  onResetConfig,
  onPickHotFolder,
  onPickWeChatDir,
  onToggleContextMenu,
  onToggleLaunchOnStartup,
  onRelaunchAsAdmin,
  onOpenConfigDir,
  onLoadTestPage,
}) => {
  const [tab, setTab] = useState<SettingsTab>("defaults");
  const [webglGlass, setWebglGlass] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem("copytool_webgl_glass") === "1";
    } catch {
      return false;
    }
  });

  if (!open) return null;

  const def = config.lastPrintSettings;
  const activePrinter =
    printers.find((p) => p.name === def.printerName) ??
    printers.find((p) => p.isDefault) ??
    printers[0] ??
    null;
  const canDuplex = activePrinter?.supportsDuplex ?? false;

  const updateDef = (patch: Partial<PrintSettings>) => {
    onUpdateDefaultPrintSettings(patch, true);
  };

  return (
    /* Clean bright Apple frosted veil — eliminates muddy dark shadows over first-level canvas */
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 flex items-center justify-center bg-[#E9EFF8]/62 backdrop-blur-md p-4"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-2xl rounded-[28px] apple-tahoe-canvas border border-white/90 shadow-[0_20px_56px_-12px_rgba(15,23,42,0.18),0_0_0_1px_rgba(15,23,42,0.05),inset_0_1px_0_rgba(255,255,255,0.98)] overflow-hidden flex flex-col max-h-[88vh]"
      >
        {/* Header */}
        <div className="px-6 py-4 border-b border-black/[0.06] bg-white/55 backdrop-blur-xl flex items-center justify-between">
          <div>
            <h2 className="text-[17px] font-semibold tracking-[-0.015em] text-[#1D1D1F]">
              偏好设置
            </h2>
            <p className="text-[12px] text-[#86868B]">
              CopyTool v{capabilities?.appVersion ?? "1.1.0"} · 默认规格 / 自动打印 / 窗口与系统 / 关于
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="关闭设置"
            title="关闭 (Esc)"
            className="w-8 h-8 rounded-full apple-glass-btn text-[#515154] flex items-center justify-center cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Clean Reorganized 4-Tab Apple Liquid Glass Navigation */}
        <div className="px-6 py-3 border-b border-black/[0.06] bg-white/40 backdrop-blur-xl">
          <GlassTabs
            aria-label="设置分类"
            surface="liquid"
            size="md"
            value={tab}
            onValueChange={setTab}
            highlightClassName="bg-white/88 backdrop-blur-md ring-1 ring-white/95 shadow-[0_2px_8px_rgba(15,23,42,0.09),inset_0_1px_0_rgba(255,255,255,0.98)]"
            className="w-full [&>[role=radio]]:flex-1 bg-white/45 backdrop-blur-md ring-1 ring-black/[0.06] shadow-[inset_0_1px_2px_rgba(15,23,42,0.04)]"
            options={[
              { value: "defaults", label: "默认规格" },
              { value: "automation", label: "自动打印" },
              { value: "window", label: "窗口与预览" },
              { value: "system", label: "系统与维护" },
              { value: "about", label: "关于" },
            ]}
          />
        </div>

        {/* Body */}
        <div className="p-6 space-y-5 overflow-y-auto flex-1">
          {/* TAB 1: 默认打印规格设定 */}
          {tab === "defaults" && (
            <>
              <div>
                <SectionHeader
                  icon={<Sliders className="w-3.5 h-3.5 text-[#007AFF]" />}
                  title="基础默认规格"
                  subtitle="修改后自动保存并立即同步到当前任务"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="默认打印机"
                    description="每次启动与自动打印优先使用的目标设备"
                    control={
                      <AppleGlassSelect
                        value={activePrinter?.name ?? ""}
                        onChange={(val) => {
                          const found = printers.find((p) => p.name === val);
                          if (!found) return;
                          const paper =
                            found.paperSizes.find((ps) => ps.code === def.paperCode) ??
                            found.paperSizes.find(
                              (ps) => ps.code === found.defaultPaperCode
                            ) ??
                            found.paperSizes[0];
                          updateDef({
                            printerName: found.name,
                            paperCode: paper?.code ?? 9,
                            paperWidthMm: paper?.widthMm ?? 210,
                            paperHeightMm: paper?.heightMm ?? 297,
                            duplex: found.supportsDuplex ? def.duplex : "simplex",
                          });
                        }}
                        options={
                          printers.length === 0
                            ? [{ value: "", label: "未检测到打印机" }]
                            : printers.map((p) => ({
                                value: p.name,
                                label: `${p.name}${p.isDefault ? " (默认)" : ""}`,
                              }))
                        }
                        className="w-[205px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认纸张尺寸"
                    description="自动匹配所选打印机支持的纸张规格（如 A4 / A3 / B5）"
                    control={
                      <AppleGlassSelect
                        value={String(def.paperCode)}
                        onChange={(val) => {
                          const code = Number(val);
                          const found = activePrinter?.paperSizes.find(
                            (p) => p.code === code
                          );
                          if (found) {
                            updateDef({
                              paperCode: found.code,
                              paperWidthMm: found.widthMm,
                              paperHeightMm: found.heightMm,
                            });
                          }
                        }}
                        options={(
                          activePrinter?.paperSizes ?? [
                            { code: 9, name: "A4", widthMm: 210, heightMm: 297 },
                          ]
                        ).map((ps) => ({
                          value: String(ps.code),
                          label: `${ps.name} (${Math.round(ps.widthMm)}×${Math.round(ps.heightMm)}mm)`,
                        }))}
                        className="w-[205px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认打印份数"
                    description="每次拖入文档默认输出的份数"
                    control={
                      <div className="flex items-center gap-2">
                        <input
                          type="number"
                          min={1}
                          max={activePrinter?.maxCopies ?? 99}
                          value={def.copies}
                          onChange={(e) => {
                            const v = Math.max(
                              1,
                              Math.min(
                                activePrinter?.maxCopies ?? 99,
                                parseInt(e.target.value, 10) || 1
                              )
                            );
                            updateDef({ copies: v });
                          }}
                          className="w-16 h-9 px-2 text-center rounded-full apple-glass-btn text-[13px] font-semibold outline-none focus:ring-2 focus:ring-[#007AFF]/40"
                        />
                        <span className="text-xs text-[#86868B]">份</span>
                      </div>
                    }
                  />

                  <SettingRow
                    title="默认色彩模式"
                    description="办公文档推荐「黑白省墨」或「清晰黑白」，合同/图片推荐「彩色」"
                    control={
                      <AppleGlassSelect
                        value={def.colorMode}
                        onChange={(val) =>
                          updateDef({ colorMode: val as ColorMode })
                        }
                        options={[
                          { value: "color", label: "彩色" },
                          { value: "grayscale", label: "黑白省墨" },
                          { value: "high_contrast_bw", label: "清晰黑白" },
                        ]}
                        className="w-[168px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认单双面"
                    description={
                      canDuplex
                        ? "当前默认打印机支持双面打印"
                        : "当前所选打印机仅支持单面输出"
                    }
                    control={
                      <AppleGlassSelect
                        disabled={!canDuplex}
                        value={canDuplex ? def.duplex : "simplex"}
                        onChange={(val) =>
                          updateDef({ duplex: val as DuplexMode })
                        }
                        options={[
                          { value: "simplex", label: "单面" },
                          { value: "long_edge", label: "双面长边翻页" },
                          { value: "short_edge", label: "双面短边翻页" },
                        ]}
                        className="w-[168px]"
                      />
                    }
                  />
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<Check className="w-3.5 h-3.5 text-[#34C759]" />}
                  title="排版与画质默认规格"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="默认纸张方向"
                    description="「智能自动」会根据文档宽高自动切换纵/横向"
                    control={
                      <AppleGlassSelect
                        value={def.orientation}
                        onChange={(val) =>
                          updateDef({ orientation: val as Orientation })
                        }
                        options={[
                          { value: "auto", label: "智能自动（推荐）" },
                          { value: "portrait", label: "纵向" },
                          { value: "landscape", label: "横向" },
                        ]}
                        className="w-[176px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认页面适配"
                    description="「防切边」自动完整保留页眉页脚与印章"
                    control={
                      <AppleGlassSelect
                        value={def.scaleMode}
                        onChange={(val) =>
                          updateDef({ scaleMode: val as ScaleMode })
                        }
                        options={[
                          { value: "fit", label: "防切边（推荐）" },
                          { value: "fill", label: "铺满纸张" },
                          { value: "actual", label: "原尺寸 100%" },
                        ]}
                        className="w-[176px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认多页拼版"
                    description="设置默认每张纸拼合的页数"
                    control={
                      <AppleGlassSelect
                        value={def.nUp}
                        onChange={(val) => updateDef({ nUp: val as NUpMode })}
                        options={[
                          { value: "one", label: "单页 (1合1)" },
                          { value: "two", label: "2合1 拼版" },
                          { value: "four", label: "4合1 拼版" },
                        ]}
                        className="w-[176px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认页边距"
                    description="控制内容区到纸张边缘的留白大小"
                    control={
                      <AppleGlassSelect
                        value={def.marginPreset}
                        onChange={(val) =>
                          updateDef({ marginPreset: val as MarginPreset })
                        }
                        options={[
                          { value: "none", label: "无边距" },
                          { value: "narrow", label: "窄边距" },
                          { value: "normal", label: "标准边距（推荐）" },
                          { value: "wide", label: "宽边距" },
                        ]}
                        className="w-[176px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认打印质量 (DPI)"
                    description="标准 300 DPI 兼顾速度与文字清晰度，照片/票据可选精细 600"
                    control={
                      <AppleGlassSelect
                        value={def.printQuality}
                        onChange={(val) =>
                          updateDef({ printQuality: val as PrintQuality })
                        }
                        options={[
                          { value: "draft", label: "极速 150 DPI" },
                          { value: "standard", label: "标准 300 DPI（推荐）" },
                          { value: "high", label: "精细 600 DPI" },
                        ]}
                        className="w-[196px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认开启拍照去灰底漂白"
                    description="常打印手机拍的资料或扫描件时开启，自动消除暗灰底色并保留红蓝印章"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#007AFF"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={def.whitenBackground}
                        onChange={(v) => updateDef({ whitenBackground: v })}
                      />
                    }
                  />
                </div>
              </div>
            </>
          )}

          {/* TAB 2: 自动打印、安全护栏与微信/热文件夹 */}
          {tab === "automation" && (
            <>
              <div>
                <SectionHeader
                  icon={<Zap className="w-3.5 h-3.5 text-[#007AFF]" />}
                  title="自动打印流程"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="拖入文件自动打印"
                    badge={config.autoPrintEnabled ? "已开启" : "手动模式"}
                    description="开启后，拖入文件、粘贴或通过悬浮球导入时将自动倒计时并出纸"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.autoPrintEnabled}
                        onChange={(v) => onUpdateConfig({ autoPrintEnabled: v })}
                      />
                    }
                  />

                  <SettingRow
                    title="自动打印倒计时"
                    description="留给肉眼核对排版的时间（设为 0 秒立即输出）"
                    control={
                      <AppleGlassSelect
                        value={String(config.autoPrintCountdownSecs)}
                        onChange={(val) =>
                          onUpdateConfig({
                            autoPrintCountdownSecs: Number(val),
                          })
                        }
                        options={[
                          { value: "0", label: "0 秒（立即打印）" },
                          { value: "2", label: "2 秒" },
                          { value: "3", label: "3 秒（推荐）" },
                          { value: "5", label: "5 秒" },
                          { value: "8", label: "8 秒" },
                          { value: "12", label: "12 秒" },
                        ]}
                        className="w-[168px]"
                      />
                    }
                  />

                  <SettingRow
                    title="打印完成后自动移出队列"
                    description="适合高频连续拖放打印，保持队列始终清爽"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.autoClearAfterPrint}
                        onChange={(v) => onUpdateConfig({ autoClearAfterPrint: v })}
                      />
                    }
                  />

                  <SettingRow
                    title="打印完成轻提示音"
                    description="任务成功发送至打印机时播放柔和提示音"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.soundFeedback}
                        onChange={(v) => onUpdateConfig({ soundFeedback: v })}
                      />
                    }
                  />
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<ShieldCheck className="w-3.5 h-3.5 text-[#FF9500]" />}
                  title="防误打护栏"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="大文档防误打阈值"
                    description="超过此页数时自动暂停倒计时，需手动确认打印"
                    control={
                      <div className="flex items-center gap-2">
                        <input
                          type="number"
                          min={5}
                          max={500}
                          value={config.autoPrintMaxPagesGuard}
                          onChange={(e) =>
                            onUpdateConfig({
                              autoPrintMaxPagesGuard: Math.max(
                                5,
                                Number(e.target.value) || 20
                              ),
                            })
                          }
                          className="w-16 h-9 px-2 text-center rounded-full apple-glass-btn text-[13px] font-semibold outline-none focus:ring-2 focus:ring-[#007AFF]/40"
                        />
                        <span className="text-xs text-[#86868B]">页</span>
                      </div>
                    }
                  />

                  <SettingRow
                    title="防重复打印保护"
                    description="短时间内重复拖入完全相同的文件时自动暂停提醒（设 0 关闭）"
                    control={
                      <div className="flex items-center gap-2">
                        <input
                          type="number"
                          min={0}
                          max={180}
                          value={config.duplicateGuardSecs}
                          onChange={(e) =>
                            onUpdateConfig({
                              duplicateGuardSecs: Math.max(
                                0,
                                Number(e.target.value) || 0
                              ),
                            })
                          }
                          className="w-16 h-9 px-2 text-center rounded-full apple-glass-btn text-[13px] font-semibold outline-none focus:ring-2 focus:ring-[#007AFF]/40"
                        />
                        <span className="text-xs text-[#86868B]">秒</span>
                      </div>
                    }
                  />
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<MessageCircle className="w-3.5 h-3.5 text-[#34C759]" />}
                  title="微信与热文件夹自动接入"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="实时监听微信新文件"
                    description="自动兼容微信 4.0 与 3.x 文件目录"
                    control={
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
                    }
                  />

                  <SettingRow
                    title="收到微信文件自动打印"
                    description="开启后微信聊天中下载文档将直接按默认规格倒计时出纸"
                    control={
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
                    }
                  />

                  <div className="py-3 flex items-center gap-2">
                    <div className="flex-1 h-8 px-3 rounded-full bg-black/[0.04] flex items-center text-[11.5px] text-[#515154] truncate">
                      {config.wechatCustomDir || "自动检测系统微信文件目录"}
                    </div>
                    <button
                      type="button"
                      onClick={onPickWeChatDir}
                      className="h-8 px-3 rounded-full apple-glass-btn text-[12px] font-medium text-[#1D1D1F] flex items-center gap-1.5 shrink-0 cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      指定微信目录
                    </button>
                  </div>

                  <SettingRow
                    title="热文件夹自动监控"
                    description="新保存到监控目录的文档将自动导入 CopyTool"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.hotFolderEnabled}
                        onChange={(v) => onUpdateConfig({ hotFolderEnabled: v })}
                      />
                    }
                  />

                  <div className="pt-3 flex items-center gap-2">
                    <div className="flex-1 h-8 px-3 rounded-full bg-black/[0.04] flex items-center text-[11.5px] text-[#515154] truncate">
                      <FolderSync className="w-3.5 h-3.5 mr-1.5 text-[#34C759] shrink-0" />
                      <span className="truncate">
                        {config.hotFolderPath || "尚未选择热文件夹目录"}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={onPickHotFolder}
                      className="h-8 px-3.5 rounded-full apple-glass-btn-blue text-white text-[12px] font-semibold flex items-center gap-1.5 shrink-0 cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      选择目录
                    </button>
                  </div>
                </div>
              </div>
            </>
          )}

          {/* TAB 3: 窗口与预览 */}
          {tab === "window" && (
            <>
              <div>
                <SectionHeader
                  icon={<Monitor className="w-3.5 h-3.5 text-[#5856D6]" />}
                  title="窗口行为与悬浮球"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="主窗口强制前台置顶"
                    badge="Win32 强置顶"
                    description="主窗口始终悬浮于其他应用之上，方便随时拖放文件"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#007AFF"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.alwaysOnTop}
                        onChange={(v) => onUpdateConfig({ alwaysOnTop: v })}
                      />
                    }
                  />

                  <SettingRow
                    title="收到新文件时强制弹出前台"
                    description="通过右键菜单、热文件夹或新文件触发时强制唤起至最前面"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.forceForegroundOnIncoming}
                        onChange={(v) =>
                          onUpdateConfig({ forceForegroundOnIncoming: v })
                        }
                      />
                    }
                  />

                  <SettingRow
                    title="启用桌面圆形悬浮球"
                    description="无边框液态玻璃悬浮球，拖入文件即按默认规格打印，双击展开主窗"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#007AFF"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.floatingBallEnabled}
                        onChange={(v) => onUpdateConfig({ floatingBallEnabled: v })}
                      />
                    }
                  />

                  <SettingRow
                    title="小窗模式始终置顶"
                    description="切换小窗模式后自动悬浮在桌面角落，支持快捷预览微信文件"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.miniAlwaysOnTop}
                        onChange={(v) => onUpdateConfig({ miniAlwaysOnTop: v })}
                      />
                    }
                  />

                  <SettingRow
                    title="关闭主窗时最小化到系统托盘"
                    description="后台常驻低内存运行，配合悬浮球与微信监听随时打印"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.closeToTray}
                        onChange={(v) => onUpdateConfig({ closeToTray: v })}
                      />
                    }
                  />
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<Eye className="w-3.5 h-3.5 text-[#007AFF]" />}
                  title="预览画布显示"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="预览渲染清晰度"
                    description="控制画布预览速度与文字锐度（不影响实际高精打印清晰度）"
                    control={
                      <AppleGlassSelect
                        value={String(config.previewDpi)}
                        onChange={(val) =>
                          onUpdateConfig({ previewDpi: Number(val) })
                        }
                        options={[
                          { value: "96", label: "极速 (96 DPI)" },
                          { value: "120", label: "均衡 (120 DPI · 推荐)" },
                          { value: "160", label: "超清 (160 DPI)" },
                        ]}
                        className="w-[186px]"
                      />
                    }
                  />

                  <SettingRow
                    title="默认显示打印机边距参考线"
                    description="在白纸预览中以淡蓝色虚线标出实际有效打印范围"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.showMarginGuide}
                        onChange={(v) => onUpdateConfig({ showMarginGuide: v })}
                      />
                    }
                  />

                  <SettingRow
                    title="高级 WebGL 实时折射特效"
                    badge="默认关闭"
                    description="默认使用全机型零卡顿纯 CSS 液态玻璃；仅建议在独立显卡电脑上开启（切换后自动刷新界面）"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#007AFF"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={webglGlass}
                        onChange={(v) => {
                          setWebglGlass(v);
                          try {
                            window.localStorage.setItem(
                              "copytool_webgl_glass",
                              v ? "1" : "0"
                            );
                          } catch {}
                          window.location.reload();
                        }}
                      />
                    }
                  />

                  <SettingRow
                    title="老旧显卡 / 驱动兼容模式"
                    description="若在老旧电脑或远程桌面上出现界面卡顿，可开启此项关闭 WebView2 GPU 加速（重启程序后生效）"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#FF9500"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.hardwareGpuDisabled}
                        onChange={(v) =>
                          onUpdateConfig({ hardwareGpuDisabled: v })
                        }
                      />
                    }
                  />
                </div>
              </div>
            </>
          )}

          {/* TAB 4: 系统与维护（含管理员权限保障） */}
          {tab === "system" && (
            <>
              <div>
                <SectionHeader
                  icon={<ShieldAlert className="w-3.5 h-3.5 text-[#007AFF]" />}
                  title="管理员权限保障"
                  subtitle={
                    capabilities?.isAdmin
                      ? "当前已运行在管理员权限模式"
                      : "当前为标准权限模式"
                  }
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="立即获取管理员权限"
                    badge={capabilities?.isAdmin ? "已提权" : "标准权限"}
                    description="遇到受限网络/共享打印机、系统目录文件或需要穿透高权限窗口置顶时，可一键提权重启"
                    control={
                      capabilities?.isAdmin ? (
                        <span className="h-8 px-3 rounded-full bg-[#34C759]/14 text-[#1E8E3E] text-[12px] font-semibold inline-flex items-center gap-1.5">
                          <CheckCircle2 className="w-3.5 h-3.5" />
                          已是管理员
                        </span>
                      ) : (
                        <button
                          type="button"
                          onClick={onRelaunchAsAdmin}
                          className="h-8 px-3.5 rounded-full apple-glass-btn-blue text-white text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer"
                        >
                          <ShieldCheck className="w-3.5 h-3.5" />
                          以管理员重启
                        </button>
                      )
                    }
                  />

                  <SettingRow
                    title="启动时自动请求管理员权限"
                    description="开启后每次启动（含右键菜单传文件）都会弹出 UAC 提权确认；日常打印建议关闭，仅在受限打印机时点上方临时提权即可"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#007AFF"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={config.requestAdminOnStartup}
                        onChange={(v) =>
                          onUpdateConfig({ requestAdminOnStartup: v })
                        }
                      />
                    }
                  />
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<Wrench className="w-3.5 h-3.5 text-[#515154]" />}
                  title="Windows 系统集成"
                />
                <div className="rounded-[20px] apple-glass-card p-4 divide-y divide-black/[0.06]">
                  <SettingRow
                    title="Windows 文件右键菜单"
                    description="添加「使用 CopyTool 极速打印」（免管理员权限）"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={capabilities?.contextMenuRegistered ?? false}
                        onChange={(v) => onToggleContextMenu(v)}
                      />
                    }
                  />

                  <SettingRow
                    title="开机自动启动 CopyTool"
                    description="随 Windows 登录自动启动（免管理员权限）"
                    control={
                      <Switch
                        size="sm"
                        theme="light"
                        color="#34C759"
                        label=""
                        lensScale={1.14}
                        refraction={8}
                        knobBounce={0.14}
                        checked={capabilities?.launchOnStartup ?? false}
                        onChange={(v) => onToggleLaunchOnStartup(v)}
                      />
                    }
                  />
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<CheckCircle2 className="w-3.5 h-3.5 text-[#34C759]" />}
                  title="引擎诊断与维护"
                />
                <div className="rounded-[20px] apple-glass-card p-4 space-y-3 text-[12px]">
                  <div className="flex items-center justify-between gap-3">
                    <div className="flex items-center gap-2">
                      <span className="text-[#515154] font-medium">PDFium 渲染引擎</span>
                      {capabilities?.pdfiumAvailable ? (
                        <span className="text-[#1E8E3E] font-medium flex items-center gap-1">
                          <CheckCircle2 className="w-3.5 h-3.5" />
                          已就绪
                        </span>
                      ) : (
                        <span className="text-[#FF9500] font-medium flex items-center gap-1">
                          <AlertTriangle className="w-3.5 h-3.5" />
                          未检测到
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      onClick={onLoadTestPage}
                      className="h-8 px-3.5 rounded-full apple-glass-btn text-[#1D1D1F] text-[12px] font-medium flex items-center gap-1.5 cursor-pointer"
                    >
                      <TestTube2 className="w-3.5 h-3.5" />
                      生成打印机测试页
                    </button>
                  </div>

                  <div className="flex items-center justify-between gap-2 border-t border-black/[0.06] pt-3">
                    <button
                      type="button"
                      onClick={onOpenConfigDir}
                      className="h-8 px-3.5 rounded-full apple-glass-btn text-[#515154] text-[12px] font-medium flex items-center gap-1.5 cursor-pointer"
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                      打开配置目录
                    </button>

                    <button
                      type="button"
                      onClick={onResetConfig}
                      className="h-8 px-3.5 rounded-full bg-[#FF3B30]/12 hover:bg-[#FF3B30] text-[#FF3B30] hover:text-white border border-[#FF3B30]/20 text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer transition-colors"
                    >
                      <RotateCcw className="w-3.5 h-3.5" />
                      恢复全部默认设置
                    </button>
                  </div>
                </div>
              </div>
            </>
          )}

          {/* TAB 5: 关于与开源许可 */}
          {tab === "about" && (
            <>
              <div className="rounded-[22px] apple-glass-card p-5 flex items-center gap-4">
                <div className="w-16 h-16 rounded-[18px] bg-white/95 border border-white shadow-[0_6px_18px_rgba(15,23,42,0.12)] p-2 shrink-0 flex items-center justify-center">
                  <img
                    src="/app-icon.png"
                    alt="CopyTool"
                    className="w-full h-full object-contain select-none"
                    draggable={false}
                  />
                </div>
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <h3 className="text-[17px] font-semibold text-[#1D1D1F]">
                      CopyTool 极速智能打印
                    </h3>
                    <span className="text-[11px] px-2 py-0.5 rounded-full bg-[#007AFF]/12 text-[#007AFF] font-semibold">
                      v{capabilities?.appVersion ?? "1.1.0"}
                    </span>
                  </div>
                  <p className="text-[12px] text-[#515154] leading-relaxed">
                    基于 Rust + Tauri v2 + Win32 GDI + PDFium 构建的 Windows 极速智能打印工具，支持拖放预览、微信速打、手机扫码隔空传图、拍照去灰底漂白与电子发票一纸两票。
                  </p>
                  <div className="pt-0.5">
                    <button
                      type="button"
                      onClick={() =>
                        void api.openExternalUrl(
                          "https://github.com/leifwong18/copytool"
                        )
                      }
                      className="text-[11.5px] text-[#007AFF] hover:underline inline-flex items-center gap-1 cursor-pointer"
                    >
                      <span>https://github.com/leifwong18/copytool</span>
                      <ExternalLink className="w-3 h-3 shrink-0" />
                    </button>
                  </div>
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<Scale className="w-3.5 h-3.5 text-[#007AFF]" />}
                  title="软件许可证"
                />
                <div className="rounded-[20px] apple-glass-card p-4 space-y-2 text-[12px] text-[#515154]">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold text-[#1D1D1F]">
                      MIT License（开源自由使用）
                    </span>
                    <span className="text-[11px] px-2 py-0.5 rounded-full bg-[#34C759]/14 text-[#1E8E3E] font-semibold">
                      MIT
                    </span>
                  </div>
                  <p className="text-[11.5px] text-[#86868B] leading-relaxed">
                    Copyright (c) 2026 Leif Wong / CopyTool Contributors. 允许自由使用、复制、修改、合并、发布与分发本软件及源码，需保留原始版权与许可声明。
                  </p>
                </div>
              </div>

              <div>
                <SectionHeader
                  icon={<Code2 className="w-3.5 h-3.5 text-[#5856D6]" />}
                  title="致谢与第三方开源项目"
                  subtitle={`共 ${OPEN_SOURCE_LICENSES.length} 项开源组件`}
                />
                <div className="rounded-[20px] apple-glass-card p-3 divide-y divide-black/[0.06]">
                  {OPEN_SOURCE_LICENSES.map((item) => (
                    <div
                      key={item.name}
                      className="py-2.5 px-1.5 first:pt-1 last:pb-1 flex items-start justify-between gap-3"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="text-[12.5px] font-semibold text-[#1D1D1F]">
                          {item.name}
                        </div>
                        <div className="text-[11.5px] text-[#86868B] leading-snug mt-0.5">
                          {item.usage}
                        </div>
                        <button
                          type="button"
                          onClick={() => void api.openExternalUrl(item.url)}
                          className="mt-1 text-[11px] text-[#007AFF] hover:underline inline-flex items-center gap-1 break-all text-left cursor-pointer"
                        >
                          <span>{item.url}</span>
                          <ExternalLink className="w-2.5 h-2.5 shrink-0" />
                        </button>
                      </div>
                      <span className="text-[10.5px] px-2 py-0.5 rounded-full bg-black/[0.05] text-[#515154] font-medium shrink-0 mt-0.5">
                        {item.license}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
