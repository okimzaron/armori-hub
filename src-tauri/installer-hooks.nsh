; Extra steps of the installer.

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
