; Custom NSIS hooks for DesktopOrganizer (Windows 11)
LangString enableAutostart 1033 "Start DesktopOrganizer automatically with Windows"

!macro NSIS_HOOK_PREFINISHPAGE
  ; Repurpose second Finish page checkbox for Windows startup autostart
  !undef MUI_FINISHPAGE_SHOWREADME_TEXT
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
  !define MUI_FINISHPAGE_SHOWREADME_TEXT "$(enableAutostart)"
  !define MUI_FINISHPAGE_SHOWREADME_FUNCTION EnableDesktopOrganizerAutostart
!macroend

Function EnableDesktopOrganizerAutostart
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DesktopOrganizer" '"$INSTDIR\${MAINBINARYNAME}.exe"'
FunctionEnd

!macro NSIS_HOOK_POSTINSTALL
  ; Always create a clean Desktop shortcut
  CreateShortCut "$DESKTOP\DesktopOrganizer.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Clean up Desktop shortcut and Windows startup registry entry on uninstall
  Delete "$DESKTOP\DesktopOrganizer.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DesktopOrganizer"
!macroend
