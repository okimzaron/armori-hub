; Extra steps of the installer.

; An update starts while the old app is still closing. On PCs with an ARM processor, Windows itself
; holds the file of a running app, and then the installer gives up. So this waits for up to 10 seconds.
!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode = 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    Push $0
    Push $1
    ${For} $0 1 50
      ClearErrors
      FileOpen $1 "$INSTDIR\${MAINBINARYNAME}.exe" a ; only works when the app is gone
      ${IfNot} ${Errors}
        FileClose $1
        ${Break}
      ${EndIf}
      Sleep 200
    ${Next}
    ClearErrors
    Pop $1
    Pop $0
  ${EndIf}
!macroend

; Version 0.1.0 carried the tools itself. Now the app downloads them, so the old ones go.
; By name, because the user can pick any folder to install in.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\bin\avcodec-63.dll"
  Delete "$INSTDIR\bin\avdevice-63.dll"
  Delete "$INSTDIR\bin\avfilter-12.dll"
  Delete "$INSTDIR\bin\avformat-63.dll"
  Delete "$INSTDIR\bin\avutil-61.dll"
  Delete "$INSTDIR\bin\ffmpeg.exe"
  Delete "$INSTDIR\bin\ffprobe.exe"
  Delete "$INSTDIR\bin\node.exe"
  Delete "$INSTDIR\bin\swresample-7.dll"
  Delete "$INSTDIR\bin\swscale-10.dll"
  Delete "$INSTDIR\bin\yt-dlp.exe"
  RMDir "$INSTDIR\bin"
!macroend

; The tools the app downloaded are about 350 MB, so they leave with it.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}\tools"
    RMDir "$LOCALAPPDATA\${BUNDLEID}"
  ${EndIf}
!macroend
