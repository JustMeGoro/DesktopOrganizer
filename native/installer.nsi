Unicode True
SetCompressor /SOLID lzma

!include "MUI2.nsh"

!define APP_NAME "DesktopOrganizer"
!define APP_VERSION "2.0.0"
!define APP_PUBLISHER "Adrian"
!define APP_EXE "DesktopOrganizer.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\DesktopOrganizer"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\release\installation.exe"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user

; Branding assets
!define MUI_ABORTWARNING
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "..\src-tauri\nsis\header.bmp"
!define MUI_HEADERIMAGE_RIGHT
!define MUI_WELCOMEFINISHPAGE_BITMAP "..\src-tauri\nsis\sidebar.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "..\src-tauri\nsis\sidebar.bmp"

; Welcome page text (Czech)
!define MUI_WELCOMEPAGE_TITLE "Vítejte v instalátoru ${APP_NAME} v${APP_VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Tento průvodce nainstaluje čistou nativní verzi ${APP_NAME} (Direct2D + DirectComposition, podpora více monitorů) do vašeho počítače.$\r$\n$\r$\nInstalace nevyžaduje oprávnění správce a zabere méně než 1 MB místa."

; Finish page checkboxes
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Spustit ${APP_NAME}"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Spouštět ${APP_NAME} automaticky s Windows"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION EnableAutoStart

; Pages
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Czech"

Function EnableAutoStart
  WriteRegStr HKCU "${RUN_KEY}" "${APP_NAME}" '"$INSTDIR\${APP_EXE}"'
FunctionEnd

Section "Instalace" SecInstall
  SetOutPath "$INSTDIR"

  ; Close any running instance before upgrading
  nsExec::ExecToStack 'taskkill /F /IM DesktopOrganizer.exe'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM DesktopOrganizer-v2-1-1.exe'
  Pop $0
  Pop $1

  ; Install native Rust binary as DesktopOrganizer.exe
  File "/oname=${APP_EXE}" "target\release\DesktopOrganizer-v2-1-1.exe"
  File "icon.ico"

  ; Create shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\icon.ico" 0
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\Odinstalovat ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\icon.ico" 0
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\icon.ico" 0

  ; Write uninstaller & Windows Installed Apps metadata
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" 950
SectionEnd

Section "Uninstall"
  nsExec::ExecToStack 'taskkill /F /IM DesktopOrganizer.exe'
  Pop $0
  Pop $1

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Odinstalovat ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"
  DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
