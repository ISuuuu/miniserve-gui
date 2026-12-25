; miniserve-gui NSIS Installer Script
; 对齐旧版 Tauri v2 perMachine 安装模式与卸载注册表标识，确保原地覆盖升级无重复项：
;   - 卸载键: HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\miniserve-gui
;   - 支持参数: /S (静默安装)、/D=<安装目录> (自定义目录)、/R (安装后自动启动)

Unicode true
SetCompressor /SOLID lzma

!ifndef APP_VERSION
  !define APP_VERSION "0.8.7"
!endif
!ifndef BINARY_PATH
  !define BINARY_PATH "..\..\..\target\release\miniserve-gui.exe"
!endif
!ifndef OUTFILE
  !define OUTFILE "miniserve-gui_${APP_VERSION}_x64-setup.exe"
!endif
!ifndef ICON_PATH
  !define ICON_PATH "..\..\icons\icon.ico"
!endif

!define PRODUCT_NAME "miniserve-gui"
!define PRODUCT_PUBLISHER "kim"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT_NAME}"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

Name "${PRODUCT_NAME} ${APP_VERSION}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\${PRODUCT_NAME}"
InstallDirRegKey HKLM "${UNINSTKEY}" "InstallLocation"
RequestExecutionLevel admin
BrandingText "${PRODUCT_NAME}"

!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION "LaunchAppAsUser"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Function .onInit
  SetRegView 64
  SetShellVarContext all
  ; 若命令行未通过 /D= 指定自定义路径，从 64 位注册表回填旧版安装目录
  ${If} $INSTDIR == "$PROGRAMFILES64\${PRODUCT_NAME}"
    ReadRegStr $0 HKLM "${UNINSTKEY}" "InstallLocation"
    ${If} $0 != ""
      StrCpy $INSTDIR $0
    ${EndIf}
  ${EndIf}
  ; 非静默安装时支持弹出语言选择（静默升级自动跳过）
  ${IfNot} ${Silent}
    !insertmacro MUI_LANGDLL_DISPLAY
  ${EndIf}
FunctionEnd

Function LaunchAppAsUser
  ; 通过 explorer.exe 以普通桌面用户会话降权启动，避免继承安装器的管理员令牌
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\miniserve-gui.exe"'
FunctionEnd

Section "MainSection" SEC01
  SetRegView 64
  SetShellVarContext all

  ; 静默升级场景：先等待旧进程自然退出（最多约 2 秒），若仍残留再强制结束并记录需重启标志
  StrCpy $R2 "0"
  StrCpy $R3 0
  wait_exit_loop:
    nsExec::ExecToStack 'cmd /c tasklist /FI "IMAGENAME eq miniserve-gui.exe" /NH | find /I "miniserve-gui.exe"'
    Pop $0
    Pop $1
    ${If} $0 != 0
      Goto wait_exit_done
    ${EndIf}
    ; 只要升级前检测到有运行中的旧实例，静默升级完成后即自动拉起新版
    StrCpy $R2 "1"
    IntOp $R3 $R3 + 1
    ${If} $R3 >= 4
      nsExec::ExecToStack 'taskkill /F /IM miniserve-gui.exe /T'
      Sleep 500
      Goto wait_exit_done
    ${EndIf}
    Sleep 500
    Goto wait_exit_loop
  wait_exit_done:

  SetOutPath "$INSTDIR"
  File "/oname=miniserve-gui.exe" "${BINARY_PATH}"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; 清理旧版可能在开始菜单根目录留下的单个快捷方式
  Delete "$SMPROGRAMS\${PRODUCT_NAME}.lnk"

  ; 快捷方式
  CreateDirectory "$SMPROGRAMS\${PRODUCT_NAME}"
  CreateShortCut "$SMPROGRAMS\${PRODUCT_NAME}\${PRODUCT_NAME}.lnk" "$INSTDIR\miniserve-gui.exe"
  CreateShortCut "$DESKTOP\${PRODUCT_NAME}.lnk" "$INSTDIR\miniserve-gui.exe"

  ; 对齐旧 Tauri v2 perMachine 卸载注册表项
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayName" "${PRODUCT_NAME}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${UNINSTKEY}" "Publisher" "${PRODUCT_PUBLISHER}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\miniserve-gui.exe"
  WriteRegStr HKLM "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoRepair" 1

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKLM "${UNINSTKEY}" "EstimatedSize" "$0"

  ; 兼容新版 /R 参数以及旧版 v0.8.2 tauri-plugin-updater（静默且强杀了仍在运行的旧进程）
  ${GetParameters} $R0
  ${GetOptions} $R0 "/R" $R1
  ${IfNot} ${Errors}
    Call LaunchAppAsUser
  ${ElseIf} ${Silent}
    ${If} $R2 == "1"
      Call LaunchAppAsUser
    ${EndIf}
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext all

  nsExec::ExecToStack 'taskkill /F /IM miniserve-gui.exe /T'
  Sleep 300

  Delete "$DESKTOP\${PRODUCT_NAME}.lnk"
  Delete "$SMPROGRAMS\${PRODUCT_NAME}\${PRODUCT_NAME}.lnk"
  RMDir "$SMPROGRAMS\${PRODUCT_NAME}"

  Delete "$INSTDIR\miniserve-gui.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  ; 清理注册表卸载信息与开机自启项
  DeleteRegKey HKLM "${UNINSTKEY}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCT_NAME}"
SectionEnd
