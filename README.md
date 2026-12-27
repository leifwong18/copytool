<div align="center">

<img src="crates/copytool-app/icons/icon.png" alt="CopyTool Logo" width="112" height="112" />

# CopyTool

**面向 Windows 的极速智能打印工具**

拖入文件、微信文档或手机扫码传图 → 实时预览真实纸张效果 → 自动倒计时出纸

![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-0078D4?style=flat-square)
![Rust](https://img.shields.io/badge/Backend-Rust%20%2B%20Tauri%20v2-orange?style=flat-square)
![Frontend](https://img.shields.io/badge/Frontend-React%2019%20%2B%20Tailwind%20CSS%20v4-38BDF8?style=flat-square)
![License](https://img.shields.io/badge/License-MIT-34C759?style=flat-square)

</div>

---

## 项目简介

**CopyTool** 是一款基于 **Rust + Tauri v2 + Win32 GDI + PDFium + React 19** 构建的 Windows 桌面打印工具，旨在消除繁琐的系统打印对话框与驱动排版错位问题。

无论是电脑本地文件、微信聊天刚收到的文档、剪贴板截图，还是手机刚拍的纸质资料，都可以一键进入所见即所得的纸张预览界面，确认无误后自动或一键输出到任意 Windows 打印机。

---

## 核心特性

### 极速接入与快捷工作流
- **全能拖放与粘贴**：支持拖入单个/多个文件与文件夹，支持 `Ctrl+V` 直接粘贴剪贴板截图、文本或已复制的文件。
- **微信文件深度集成**：自动识别微信 4.0 与 3.x 接收目录，支持实时监听新文档、抽屉快捷预览/速打，以及小窗模式直接浏览微信文件。
- **手机局域网扫码隔空打印**：内置纯 Rust 异步 HTTP 接收服务并生成二维码，同一 Wi-Fi 下手机扫码即可免数据线上传相册照片、直接拍照、PDF 或文字直达打印队列（自动识别物理 Wi-Fi / 以太网 IP，过滤常见 VPN 与虚拟网卡）。
- **桌面悬浮球与窗口形态**：提供无边框圆形桌面悬浮球（拖入即打、双击回主窗）、置顶小窗模式、强制前台置顶、热文件夹自动监控、Windows 文件右键菜单一键打印与系统托盘常驻。

### 所见即所得预览与智能文档增强
- **真实纸张与硬件边距预览**：按目标打印机的真实纸张规格、物理不可打印边距、纵横方向、防切边缩放、2合1 / 4合1 拼版、黑白省墨 / 清晰黑白、亮度对比度与斜向水印实时渲染。
- **拍照文档 / 扫描件一键去灰底漂白**：通过局部光照归一化算法消除手机拍摄产生的暗灰纸底与阴影，还原纯白背景更省墨，同时精准保留红/蓝印章与彩色批注。
- **电子发票智能拼版**：自动识别电子发票，支持一键切换 A4 纵向一纸两票、多张发票快速合成，并可开启居中淡灰裁剪虚线。
- **可视化选页与单页调整**：底部缩略图胶片条支持逐页点击剔除/恢复打印，以及对歪斜页面单独旋转 90°。
- **打印前真实耗纸估算**：结合拼版、单双面、页码筛选与份数，实时计算实际耗纸张数与省纸量。

### 高兼容性打印与防误打保护
- **多格式原生兼容**：
  - **PDF / 电子发票 / 印章**：内置 `PDFium` 高精度渲染，避免驱动字体缺失与印章丢色。
  - **图片 / 手机照片**：支持 JPG / PNG / WEBP / BMP / GIF / TIFF / ICO，自动读取 EXIF 扶正方向。
  - **纯文本 / 代码 / Markdown**：自动探测 UTF-8 / GBK / GB18030 / UTF-16 编码，杜绝中文乱码。
  - **Office / WPS 文档**：静默调用本机 Microsoft Office / WPS COM 转换（Excel 自动启用「所有列缩放到一页宽」防拆页），无 Office 环境内置纯 Rust `.docx` 提取兜底。
- **99%+ 打印机兼容**：统一走 Win32 GDI 流式逐页渲染输出，兼容老旧、网络共享、热敏与虚拟打印机。
- **防误打护栏**：超过阈值页数或短时间内重复拖入相同文件（SHA-256 指纹校验）时自动暂停倒计时并提醒。
- **跨机自适应液态玻璃界面**：采用 Apple Liquid Glass 浅色视觉体系；自动探测本机 GPU 能力，在无硬件加速、老旧核显或远程桌面环境下自动切换为纯 CSS 高保真液态玻璃，保持流畅响应。

---

## 快速使用

1. 前往本仓库 **Releases** 页面下载最新安装包 `CopyTool_x.x.x_x64_Setup.exe` 并双击安装（支持通过 Windows「已安装的应用」或开始菜单一键卸载）。
2. 启动 CopyTool 后，将任意文档拖入窗口、按 `Ctrl+V` 粘贴、点击顶部「微信」或「手机扫码」图标导入文件。
3. 核对纸张预览效果，自动倒计时结束或按 `Enter` 立即出纸。

---

## 项目结构

```text
copytool/
├── Cargo.toml                  # Rust Workspace 配置
├── LICENSE                     # MIT 开源许可证
├── crates/
│   ├── copytool-core/          # 配置持久化、排版几何计算、打印历史、防误打护栏
│   ├── copytool-convert/       # 文档引擎 (PDFium / Image+EXIF / Text+GBK / Office COM / 漂白 / 拼版)
│   ├── copytool-print-win/     # Win32 打印机枚举、能力探测、流式 GDI 打印与系统集成
│   └── copytool-app/           # Tauri v2 主应用、系统托盘、单实例、悬浮球、微信/热文件夹/局域网传图
├── ui/                         # React 19 + TypeScript + Tailwind CSS v4 前端界面
├── installer/                  # NSIS 3 Windows 安装与卸载打包脚本
└── assets/pdfium/bin/          # PDFium 运行时动态库
```

---

## 本地构建

### 环境要求
- Windows 10 / 11 (x64)
- Rust 工具链 (1.80+)
- Node.js (20+)
- NSIS 3（仅制作 `.exe` 安装包时需要）

### 编译步骤

```powershell
# 1. 构建前端资源
cd ui
npm install
npm run build

# 2. 编译 Windows Release 主程序
cd ..
cargo build --release -p copytool-app

# 3. 打包 Windows 安装程序（可选）
powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1
```

---

## 致谢与第三方开源项目

CopyTool 的实现离不开以下优秀开源项目的支持（共 36 项）：

| 项目 | 许可证 | 用途 |
| :--- | :--- | :--- |
| [Tauri (v2)](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT | 桌面应用核心框架、WebView2 宿主、原生窗口与系统托盘 |
| [tauri-plugin-dialog](https://github.com/tauri-apps/plugins-workspace) | Apache-2.0 / MIT | 原生 Windows 文件与文件夹选择对话框 |
| [tauri-plugin-single-instance](https://github.com/tauri-apps/plugins-workspace) | Apache-2.0 / MIT | 单实例运行保护与右键菜单 / 命令行文件参数转发 |
| [windows-rs](https://github.com/microsoft/windows-rs) | MIT / Apache-2.0 | Win32 GDI 打印内核、打印机枚举、注册表与窗口控制 |
| [PDFium](https://pdfium.googlesource.com/pdfium) | Apache-2.0 / BSD-3-Clause | Chromium 高精度 PDF 与电子发票渲染引擎 |
| [pdfium-render](https://github.com/ajrcarey/pdfium-render) | MIT / Apache-2.0 | PDFium 动态库的安全 Rust 语言绑定 |
| [Tokio](https://github.com/tokio-rs/tokio) | MIT | 异步运行时与手机局域网扫码隔空传图 HTTP 服务 |
| [image-rs](https://github.com/image-rs/image) | MIT / Apache-2.0 | 多格式图片编解码、缩放旋转、去灰底漂白与多页拼版合成 |
| [kamadak-exif](https://github.com/kamadak/exif-rs) | BSD-2-Clause | 手机照片 EXIF 拍摄方向读取与自动扶正 |
| [cosmic-text](https://github.com/pop-os/cosmic-text) | MIT / Apache-2.0 | 纯文本排版、中文混排、斜向水印与页码绘制 |
| [chardetng](https://github.com/hsivonen/chardetng) | Apache-2.0 / MIT | UTF-8 / GBK / GB18030 / UTF-16 智能编码探测防乱码 |
| [encoding_rs](https://github.com/hsivonen/encoding_rs) | Apache-2.0 / MIT | 高性能多编码文本字符集解码库 |
| [zip-rs](https://github.com/zip-rs/zip2) | MIT | 无 Office 环境下的 `.docx` 压缩包解析兜底 |
| [quick-xml](https://github.com/tafia/quick-xml) | MIT | `.docx` 内嵌 XML 文本内容快速提取 |
| [notify](https://github.com/notify-rs/notify) | CC0-1.0 | 微信文件目录与热文件夹实时文件系统监听 |
| [arboard](https://github.com/1Password/arboard) | MIT / Apache-2.0 | 系统剪贴板截图与文字内容读取 |
| [Serde](https://github.com/serde-rs/serde) | MIT / Apache-2.0 | Rust 结构体序列化与反序列化核心框架 |
| [serde_json](https://github.com/serde-rs/json) | MIT / Apache-2.0 | JSON 配置文件持久化与前后端 IPC 数据交换 |
| [anyhow](https://github.com/dtolnay/anyhow) | MIT / Apache-2.0 | 统一错误处理与错误上下文链路 |
| [tracing / tracing-subscriber](https://github.com/tokio-rs/tracing) | MIT | 结构化运行日志与诊断信息采集 |
| [chrono](https://github.com/chronotope/chrono) | MIT / Apache-2.0 | 打印历史与文件修改时间戳格式化 |
| [uuid](https://github.com/uuid-rs/uuid) | Apache-2.0 / MIT | 文档队列与打印作业唯一标识生成 |
| [sha2 (RustCrypto)](https://github.com/RustCrypto/hashes) | MIT / Apache-2.0 | 文件 SHA-256 指纹计算与防重复打印校验 |
| [hex](https://github.com/KokaKiwi/rust-hex) | MIT / Apache-2.0 | SHA-256 摘要十六进制编码转换 |
| [base64](https://github.com/marshallpierce/rust-base64) | MIT / Apache-2.0 | 纸张预览图与缩略图 Base64 编码传输 |
| [directories](https://github.com/dirs-dev/directories-rs) | MIT / Apache-2.0 | Windows 用户配置目录与缓存路径定位 |
| [React (v19)](https://github.com/facebook/react) | MIT | 声明式组件化前端用户界面框架 |
| [TypeScript](https://github.com/microsoft/TypeScript) | Apache-2.0 | 静态类型检查与前端工程开发语言 |
| [Vite](https://github.com/vitejs/vite) | MIT | 前端极速构建与模块打包工具 |
| [Tailwind CSS (v4)](https://github.com/tailwindlabs/tailwindcss) | MIT | 原子化响应式样式与 24 栏栅格布局体系 |
| [Three.js](https://github.com/mrdoob/three.js) | MIT | WebGL 实时折射与液态玻璃着色器渲染 |
| [Liquid Glass React](https://github.com/bilalgursen/liquid-glass) | MIT | Apple Liquid Glass 液态玻璃交互组件设计参考与实现 |
| [@ui-sdk/core & @ui-sdk/react](https://github.com/vercel-labs/ui) | Apache-2.0 | 无障碍基础交互原语与状态机封装 |
| [Lucide Icons](https://github.com/lucide-icons/lucide) | ISC | 极简风格线性矢量图标集 |
| [node-qrcode](https://github.com/soldair/node-qrcode) | MIT | 手机局域网扫码上传二维码本地生成 |
| [NSIS](https://sourceforge.net/projects/nsis) | zlib/libpng | Windows 标准安装向导与系统完整卸载封装工具 |

---

## 开源许可证

本项目基于 [MIT License](LICENSE) 开源发布。
