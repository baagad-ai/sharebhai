!define STARTKEY "Software\sharebhai\Install"
!define STARTVALUE "StartWithWindows"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define MENUKEY "Software\Classes\*\shell\sharebhai"

!macro NSIS_HOOK_PREINSTALL
  ${If} ${Silent}
  ${OrIf} $PassiveMode = 1
    ${GetOptions} $CMDLINE "/STARTWITHWINDOWS=" $0
    ${IfNot} ${Errors}
    ${AndIf} $0 == "0"
      StrCpy $StartOff "1"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $UpdateMode <> 1
    ${If} $StartOff == "1"
      WriteRegDWORD HKCU "${STARTKEY}" "${STARTVALUE}" 0
    ${Else}
      WriteRegDWORD HKCU "${STARTKEY}" "${STARTVALUE}" 1
    ${EndIf}
  ${EndIf}
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  CreateShortCut "$SENDTO\sharebhai.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "--pick" "$INSTDIR\${MAINBINARYNAME}.exe" 0 SW_SHOWNORMAL "" "Send to sharebhai"
  nsExec::Exec '"$SYSDIR\ie4uinit.exe" -show'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "${RUNKEY}" "${PRODUCTNAME}"
    DeleteRegKey HKCU "${MENUKEY}"
    SetShellVarContext current
    Delete "$SENDTO\sharebhai.lnk"
    DeleteRegKey HKCU "${STARTKEY}"
    DeleteRegKey HKCU "Software\sharebhai"
    nsExec::Exec 'netsh advfirewall firewall delete rule name=all program="$INSTDIR\${MAINBINARYNAME}.exe"'
    Pop $0
    ${If} $DeleteAppDataCheckboxState = 1
      SetShellVarContext current
      RmDir /r "$APPDATA\sharebhai"
    ${EndIf}
  ${EndIf}
!macroend
