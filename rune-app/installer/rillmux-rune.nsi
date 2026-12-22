; Per-user installer of the Rune app, beside the Tauri app. Built by
; scripts/build-rune-installer.mjs, which passes the defines without a value here.
;
;   /UPDATE   started by the app itself: no questions, then start the new version
;   /S        silent, and does not start the app

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh

!define NAME "Rillmux Rune"
!define EXE "${NAME}.exe"
!define APP_ID "com.wibias.rillmux.rune"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define SCHEME_KEY "Software\Classes\stg"
!define OPEN_LINK '"$INSTDIR\${EXE}" "%1"'

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\${NAME}"
BrandingText "${NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${NAME}"
VIAddVersionKey FileDescription "${NAME} setup"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey CompanyName "Wibias"
VIAddVersionKey LegalCopyright "Wibias"

Var Update

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipInUpdate
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipInUpdate
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE English

; The app takes a moment to end its streams. Windows lets nobody write to a
; program that still runs, so being able to is the sign that it is gone.
!macro WaitForExit UN
Function ${UN}WaitForExit
  ${IfNot} ${FileExists} "$INSTDIR\${EXE}"
    Return
  ${EndIf}
  again:
  StrCpy $1 0
  ${Do}
    ClearErrors
    FileOpen $0 "$INSTDIR\${EXE}" a
    ${IfNot} ${Errors}
      FileClose $0
      Return
    ${EndIf}
    Sleep 250
    IntOp $1 $1 + 1
  ${LoopUntil} $1 >= 80
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION \
    "${NAME} is still running. Quit it from its tray icon, then try again." \
    /SD IDCANCEL IDRETRY again
  SetErrorLevel 1
  Quit
FunctionEnd
!macroend
!insertmacro WaitForExit ""
!insertmacro WaitForExit "un."

Function .onInit
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${If} ${Errors}
    StrCpy $Update 0
  ${Else}
    StrCpy $Update 1
    SetAutoClose true
  ${EndIf}
FunctionEnd

Function SkipInUpdate
  ${If} $Update = 1
    Abort
  ${EndIf}
FunctionEnd

Section
  Call WaitForExit
  ; An older Streamlink must not leave files among the new one's.
  RMDir /r "$INSTDIR\resources\streamlink"

  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "${APP}"
  SetOutPath "$INSTDIR\resources\streamlink"
  File /r "${STREAMLINK}\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"

  ; Links stay with the Tauri app where it is installed.
  ReadRegStr $0 HKCU "${SCHEME_KEY}\shell\open\command" ""
  ${If} $0 == ""
  ${OrIf} $0 == '${OPEN_LINK}'
    WriteRegStr HKCU "${SCHEME_KEY}" "" "URL:stg"
    WriteRegStr HKCU "${SCHEME_KEY}" "URL Protocol" ""
    WriteRegStr HKCU "${SCHEME_KEY}\DefaultIcon" "" '"$INSTDIR\${EXE}",0'
    WriteRegStr HKCU "${SCHEME_KEY}\shell\open\command" "" '${OPEN_LINK}'
  ${EndIf}

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\${EXE}"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "wibias"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "https://github.com/Wibias/Rillmux"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
  ${If} $Update = 1
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
FunctionEnd

; Settings and logs stay for a later install. The Tauri app shares the logins.
Section Uninstall
  Call un.WaitForExit
  RMDir /r "$INSTDIR\resources\streamlink"
  RMDir "$INSTDIR\resources"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  ReadRegStr $0 HKCU "${SCHEME_KEY}\shell\open\command" ""
  ${If} $0 == '${OPEN_LINK}'
    DeleteRegKey HKCU "${SCHEME_KEY}"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${APP_ID}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
