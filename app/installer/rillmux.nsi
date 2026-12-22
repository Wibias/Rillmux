; Per-user installer. Built by scripts/build-installer.mjs, which passes the
; defines without a value here.
;
;   /UPDATE   started by the app itself: no questions, then start the new version
;   /S        silent, and does not start the app
;
; Up to 0.5.31 Rillmux was a Tauri app. Its updater runs this installer with
; "/P /R /UPDATE /ARGS ...", so folder, program name, registry keys and shortcut
; id must stay the ones it used: that is what makes this an update in place.

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include Win\COM.nsh
!include Win\Propkey.nsh

; Another name and scheme give a test installer that leaves the real app alone.
!ifndef NAME
  !define NAME "Rillmux"
!endif
!ifndef SCHEME
  !define SCHEME "stg"
!endif
!define EXE "${NAME}.exe"
!define APP_ID "com.wibias.rillmux"
!define INSTALL_KEY "Software\wibias\${NAME}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define SCHEME_KEY "Software\Classes\${SCHEME}"
!define OPEN_LINK '"$INSTDIR\${EXE}" "%1"'

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\${NAME}"
InstallDirRegKey HKCU "${INSTALL_KEY}" ""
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

; The Tauri app kept Streamlink's parts directly in `resources`.
!macro RemoveResources
  RMDir /r "$INSTDIR\resources\streamlink"
  RMDir /r "$INSTDIR\resources\ffmpeg"
  RMDir /r "$INSTDIR\resources\pkgs"
  RMDir /r "$INSTDIR\resources\Python"
  Delete "$INSTDIR\resources\.gitkeep"
  Delete "$INSTDIR\resources\README.md"
  RMDir "$INSTDIR\resources"
!macroend

; Windows groups a pinned shortcut with the running app by this id.
!macro SetShortcutId SHORTCUT ID
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${SHORTCUT}", ${STGM_READWRITE})'
      ${IUnknown::QueryInterface} $0 '("${IID_IPropertyStore}",.r2)'
      ${If} $2 P<> 0
        System::Call 'Oleaut32::SysAllocString(w "${ID}") p.r3'
        System::Call '*${SYSSTRUCT_PROPERTYKEY}(${PKEY_AppUserModel_ID})p.r4'
        System::Call '*${SYSSTRUCT_PROPVARIANT}(${VT_BSTR},,p $3)p.r5'
        ${IPropertyStore::SetValue} $2 '($4,$5)'
        System::Call 'Oleaut32::SysFreeString(p $3)'
        System::Free $4
        System::Free $5
        ${IPropertyStore::Commit} $2 ""
        ${IUnknown::Release} $2 ""
        ${IPersistFile::Save} $1 '("${SHORTCUT}",1)'
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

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
  !insertmacro RemoveResources

  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "${APP}"
  SetOutPath "$INSTDIR\resources\streamlink"
  File /r "${STREAMLINK}\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; An update does not bring back a shortcut the user deleted.
  ${If} $Update = 0
    CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"
    !insertmacro SetShortcutId "$SMPROGRAMS\${NAME}.lnk" "${APP_ID}"
  ${EndIf}

  WriteRegStr HKCU "${SCHEME_KEY}" "" "URL:${SCHEME}"
  WriteRegStr HKCU "${SCHEME_KEY}" "URL Protocol" ""
  WriteRegStr HKCU "${SCHEME_KEY}\DefaultIcon" "" '"$INSTDIR\${EXE}",0'
  WriteRegStr HKCU "${SCHEME_KEY}\shell\open\command" "" '${OPEN_LINK}'

  WriteRegStr HKCU "${INSTALL_KEY}" "" "$INSTDIR"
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

; Settings, logs and logins stay for a later install.
Section Uninstall
  Call un.WaitForExit
  !insertmacro RemoveResources
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  ReadRegStr $0 HKCU "${SCHEME_KEY}\shell\open\command" ""
  ${If} $0 == '${OPEN_LINK}'
    DeleteRegKey HKCU "${SCHEME_KEY}"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${APP_ID}"
  DeleteRegKey HKCU "${INSTALL_KEY}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
