; Instalador do Monitor de hardware.
;
; Requer o NSIS 3 (makensis). Para gerar o pacote:
;
;   cargo build --release -p pcstats
;   makensis installer\pcstats.nsi
;
; O resultado sai em target\release\pcstats-<versao>-setup.exe.
; O script espera pcstats.exe ja compilado em ..\target\release\ e aborta
; com uma mensagem clara quando ele nao esta la.

Unicode true
!include "MUI2.nsh"

!define APP_NAME "PcStats"
!define APP_ID "pcstats"
!define APP_VERSION "0.1.0"
!define APP_PUBLISHER "pcstats"
!define APP_EXE "pcstats.exe"
!define APP_SITE "https://pawnio.eu"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"

!define SOURCE_EXE "..\target\release\${APP_EXE}"
!define SOURCE_LICENSE "..\LICENSE"
!define SOURCE_NOTICES "..\THIRD-PARTY-NOTICES.md"
!define SOURCE_README "..\README.md"

; O executavel tem de existir quando o instalador e gerado: os caminhos acima
; sao relativos ao script e nao existem na maquina de quem instala.
!if /FILEEXISTS "${SOURCE_EXE}"
!else
    !error "pcstats.exe nao encontrado em target\release. Compile antes com: cargo build --release -p pcstats"
!endif

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\target\release\${APP_ID}-${APP_VERSION}-setup.exe"
InstallDir "$PROGRAMFILES64\${APP_ID}"
InstallDirRegKey HKLM "${UNINST_KEY}" "InstallLocation"
; Instalar em Program Files ja exige administrador; e o proprio programa
; tambem precisa, porque as leituras de MSR passam pelo PawnIO.
RequestExecutionLevel admin
SetCompressor /SOLID lzma

VIProductVersion "0.1.0.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "FileDescription" "Instalador do ${APP_NAME}"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "LegalCopyright" "MIT"

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o ${APP_NAME} agora"
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\README.md"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Abrir o README"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SOURCE_LICENSE}"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "PortugueseBR"

; Antes de qualquer pagina: o driver.
Function .onInit
    ; O programa e de 64 bits e as chaves ficam na visao de 64 bits.
    SetRegView 64
    ; Instalacao para todos os usuarios: atalhos no menu Iniciar e na area de
    ; trabalho comuns, a condizer com %ProgramFiles%.
    SetShellVarContext all
    ReadRegStr $0 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO" "InstallLocation"
    StrCmp $0 "" checkDefault havePawnIo

checkDefault:
    IfFileExists "$PROGRAMFILES64\PawnIO\PawnIOLib.dll" havePawnIo warnPawnIo

warnPawnIo:
    IfSilent havePawnIo
    MessageBox MB_YESNO|MB_ICONEXCLAMATION "O driver PawnIO nao foi encontrado.$\n$\nEle e o que permite ler temperatura, clock, tensao e potencia da CPU. Sem ele o programa abre normalmente e mostra o resto, so com os campos da CPU vazios.$\n$\nAbrir a pagina do driver agora?" IDNO havePawnIo
    ExecShell "open" "${APP_SITE}"

havePawnIo:
FunctionEnd

Section "${APP_NAME}" SecMain
    SectionIn RO
    SetOutPath "$INSTDIR"
    File "${SOURCE_EXE}"
    File "${SOURCE_LICENSE}"
    File "${SOURCE_NOTICES}"
    File "${SOURCE_README}"

    WriteUninstaller "$INSTDIR\${APP_ID}-uninstall.exe"

    ; Entrada em "Aplicativos e recursos".
    WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
    WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
    WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" "$\"$INSTDIR\${APP_ID}-uninstall.exe$\""
    WriteRegStr HKLM "${UNINST_KEY}" "QuietUninstallString" "$\"$INSTDIR\${APP_ID}-uninstall.exe$\" /S"
    WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
    WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1

    ; Permite digitar "pcstats" no Executar.
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\App Paths\${APP_EXE}" "" "$INSTDIR\${APP_EXE}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\App Paths\${APP_EXE}" "Path" "$INSTDIR"

    ; O atalho pede o UAC sozinho: o manifesto do executavel ja exige elevacao.
    CreateDirectory "$SMPROGRAMS\${APP_NAME}"
    CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
    CreateShortcut "$SMPROGRAMS\${APP_NAME}\Desinstalar.lnk" "$INSTDIR\${APP_ID}-uninstall.exe"

    ; A pasta de dados de %APPDATA% fica para o proprio programa criar: o
    ; instalador roda elevado e nao deve escrever no perfil de outro usuario.
SectionEnd

Section "Atalho na area de trabalho" SecDesktop
    CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

Section "Uninstall"
    SetRegView 64
    SetShellVarContext all

    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\${APP_ID}-uninstall.exe"
    RMDir "$INSTDIR"

    Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\${APP_NAME}\Desinstalar.lnk"
    RMDir "$SMPROGRAMS\${APP_NAME}"
    Delete "$DESKTOP\${APP_NAME}.lnk"

    DeleteRegKey HKLM "${UNINST_KEY}"
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\App Paths\${APP_EXE}"

    ; Perfis, atalho de teclado e registro ficam no perfil do usuario: pergunta
    ; antes de apagar.
    IfFileExists "$APPDATA\${APP_ID}\*.*" askData done
askData:
    IfSilent done
    MessageBox MB_YESNO|MB_ICONQUESTION "Apagar tambem os perfis, o atalho de teclado e os arquivos de registro em %APPDATA%\${APP_ID}?" IDNO done
    RMDir /r "$APPDATA\${APP_ID}"
done:
SectionEnd
