; Installer NSIS Pengatur OpenCode (per-pengguna, tanpa hak admin).
; Dikompilasi lokal dari Linux: makensis -DVERSION=2.1.0 \
;   -DEXE=.../pengatur-opencode.exe -DDLL=.../WebView2Loader.dll \
;   -DOUT=.../Pengatur-OpenCode-2.1.0-x64-setup.exe installer/windows.nsi
; Rilis resmi GitHub Actions memakai bundler NSIS Tauri.
Unicode True
!include "MUI2.nsh"
!ifndef VERSION
  !define VERSION "2.1.0"
!endif
!ifndef EXE
  !define EXE "..\src-tauri\target\x86_64-pc-windows-gnu\release\pengatur-opencode.exe"
!endif
!ifndef DLL
  !define DLL "..\src-tauri\target\x86_64-pc-windows-gnu\release\WebView2Loader.dll"
!endif
!ifndef OUT
  !define OUT "Pengatur-OpenCode-${VERSION}-x64-setup.exe"
!endif

Name "Pengatur OpenCode"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Pengatur OpenCode"
InstallDirRegKey HKCU "Software\Pengatur OpenCode" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Pengatur OpenCode"
VIAddVersionKey "FileDescription" "Pengatur OpenCode ${VERSION} - atur provider & API key OpenCode"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "M4sr"

!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Pengatur OpenCode.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

Section "Pengatur OpenCode" SecMain
  SetOutPath "$INSTDIR"
  File "/oname=Pengatur OpenCode.exe" "${EXE}"
  File "${DLL}"
  File "..\PANDUAN.txt"
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Pengatur OpenCode" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengaturOpenCode" "DisplayName" "Pengatur OpenCode"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengaturOpenCode" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengaturOpenCode" "Publisher" "M4sr"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengaturOpenCode" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengaturOpenCode" "DisplayIcon" "$INSTDIR\Pengatur OpenCode.exe"
  CreateDirectory "$SMPROGRAMS\Pengatur OpenCode"
  CreateShortcut "$SMPROGRAMS\Pengatur OpenCode\Pengatur OpenCode.lnk" "$INSTDIR\Pengatur OpenCode.exe"
  CreateShortcut "$DESKTOP\Pengatur OpenCode.lnk" "$INSTDIR\Pengatur OpenCode.exe"

  ; WebView2 Runtime: unduh bootstrapper resmi Microsoft bila belum ada.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    DetailPrint "Mengunduh Microsoft Edge WebView2 Runtime..."
    nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest -Uri https://go.microsoft.com/fwlink/p/?LinkId=2124703 -OutFile $TEMP\MicrosoftEdgeWebview2Setup.exe"'
    IfFileExists "$TEMP\MicrosoftEdgeWebview2Setup.exe" 0 +3
      nsExec::ExecToLog '"$TEMP\MicrosoftEdgeWebview2Setup.exe" /silent /install'
      Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
  ${EndIf}
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\Pengatur OpenCode.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\PANDUAN.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Pengatur OpenCode\Pengatur OpenCode.lnk"
  RMDir "$SMPROGRAMS\Pengatur OpenCode"
  Delete "$DESKTOP\Pengatur OpenCode.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PengaturOpenCode"
  DeleteRegKey HKCU "Software\Pengatur OpenCode"
SectionEnd
