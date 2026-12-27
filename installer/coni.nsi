; coniWinMarkdownPreviewer NSIS installer
!include "MUI2.nsh"

Name "coniWinMarkdownPreviewer"
!ifndef PROJECTDIR
  !define PROJECTDIR "."
!endif
OutFile "${PROJECTDIR}\dist\coniWinMarkdownPreviewer-Setup.exe"
InstallDir "$PROGRAMFILES64\coniWinMarkdownPreviewer"
RequestExecutionLevel admin

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\coniWinMarkdownPreviewer"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Install"
    SetRegView 64
    SetOutPath "$INSTDIR"
    File "${PROJECTDIR}\target\release\coni_win_markdown_previewer.dll"

    DetailPrint "Registering preview handler..."
    ExecWait '"$SYSDIR\regsvr32.exe" /s "$INSTDIR\coni_win_markdown_previewer.dll"' $0
    ${If} $0 != 0
        MessageBox MB_OK "Registration failed (exit code $0)."
    ${EndIf}

    WriteUninstaller "$INSTDIR\Uninstall.exe"

    WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "coniWinMarkdownPreviewer"
    WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" "$INSTDIR\Uninstall.exe"
    WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\coni_win_markdown_previewer.dll"
    WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "coniWinMarkdownPreviewer"
SectionEnd

Section "Uninstall"
    SetRegView 64
    ExecWait '"$SYSDIR\regsvr32.exe" /u /s "$INSTDIR\coni_win_markdown_previewer.dll"'
    Delete "$INSTDIR\coni_win_markdown_previewer.dll"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKLM "${UNINSTALL_KEY}"
SectionEnd