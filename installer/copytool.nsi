; CopyTool Windows Installer Script (NSIS 3 Unicode + MUI2)
; Produces a self-contained setup EXE with full Windows Add/Remove Programs uninstallation.

Unicode True

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define APP_NAME "CopyTool"
!define APP_DISPLAY_NAME "CopyTool 极速智能打印"
!define APP_VERSION "1.1.0"
!define APP_PUBLISHER "CopyTool"
!define APP_EXE "CopyTool.exe"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CopyTool"
!define RUN_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define CONTEXT_MENU_REG_KEY "Software\Classes\*\shell\CopyToolPrint"

!ifndef PAYLOAD_DIR
  !define PAYLOAD_DIR "..\dist-portable\CopyTool"
!endif
!ifndef ICON_PATH
  !define ICON_PATH "..\crates\copytool-app\icons\icon.ico"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\dist-installer\CopyTool_${APP_VERSION}_x64_Setup.exe"
!endif

Name "${APP_DISPLAY_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINSTALL_REG_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUnInstDetails show

; Version metadata embedded in Setup EXE properties
VIProductVersion "1.1.0.0"
VIAddVersionKey /LANG=2052 "ProductName" "${APP_DISPLAY_NAME}"
VIAddVersionKey /LANG=2052 "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey /LANG=2052 "FileDescription" "${APP_DISPLAY_NAME} 安装程序"
VIAddVersionKey /LANG=2052 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=2052 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=2052 "LegalCopyright" "Copyright (C) 2026 CopyTool"

; Modern UI 2 styling
!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "安装完成后立即启动 ${APP_NAME}"
!define MUI_WELCOMEPAGE_TITLE "欢迎使用 ${APP_DISPLAY_NAME} 安装向导"
!define MUI_WELCOMEPAGE_TEXT "本向导将在您的电脑上安装 ${APP_DISPLAY_NAME} (${APP_VERSION})。$\r$\n$\r$\n特性：$\r$\n• 拖放文件、微信文档与手机局域网扫码隔空传图实时预览并自动打印$\r$\n• 拍照文档一键去灰底漂白、电子发票一纸两票+裁剪虚线、可视化选页与快捷预设$\r$\n• 内置 PDFium 高精渲染引擎与高兼容 Win32 打印内核$\r$\n• 支持随时通过 Windows「已安装的应用」或开始菜单一键卸载$\r$\n$\r$\n单击「下一步」继续安装。"

; Installer Pages
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

; Uninstaller Pages
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Simplified Chinese UI Language
!insertmacro MUI_LANGUAGE "SimpChinese"

; Helper macro: gracefully stop any running CopyTool instance before file operations
!macro CloseRunningApp
  nsExec::ExecToLog 'taskkill /F /IM "${APP_EXE}"'
  Pop $0
  Sleep 400
!macroend

Section "主程序（必选）" SecMain
  SectionIn RO

  !insertmacro CloseRunningApp

  SetOutPath "$INSTDIR"

  ; Install application files
  File "${PAYLOAD_DIR}\CopyTool.exe"
  File "${PAYLOAD_DIR}\pdfium.dll"
  File "${PAYLOAD_DIR}\WebView2Loader.dll"
  File "${PAYLOAD_DIR}\README.md"

  ; Generate standard Uninstaller
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Compute installed directory size in KB for Windows Settings
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0

  ; Register in Windows Settings -> Apps -> Installed apps / Control Panel
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_DISPLAY_NAME}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayIcon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "EstimatedSize" "$0"
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoRepair" 1

  ; Start Menu Shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}（兼容安全模式）.lnk" "$INSTDIR\${APP_EXE}" "--safe-mode" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

  ; Desktop Shortcut
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

Section "Uninstall"
  !insertmacro CloseRunningApp

  ; Remove installed files
  Delete "$INSTDIR\CopyTool.exe"
  Delete "$INSTDIR\pdfium.dll"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  ; Remove shortcuts
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}（兼容安全模式）.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  ; Clean up Windows uninstall, startup, and Explorer context menu registry entries
  DeleteRegKey HKCU "${UNINSTALL_REG_KEY}"
  DeleteRegValue HKCU "${RUN_REG_KEY}" "${APP_NAME}"
  DeleteRegKey HKCU "${CONTEXT_MENU_REG_KEY}"

  ; In interactive uninstall, ask whether to also remove user config & print history
  ${IfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION "是否同时清除 ${APP_NAME} 的个人配置与打印历史记录？$\r$\n（选「否」将保留偏好设置以便日后重装）" IDNO skip_user_data
      RMDir /r "$APPDATA\copytool"
    skip_user_data:
  ${EndIf}
SectionEnd
