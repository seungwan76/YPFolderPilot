!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    MessageBox MB_OK|MB_ICONINFORMATION "FolderPilot을 실행하려면 Microsoft Edge WebView2 Runtime이 필요합니다.$\r$\n현재 PC에 WebView2 Runtime이 설치되어 있지 않습니다.$\r$\n다운로드를 위해 인터넷에 연결한 뒤 설치를 계속 진행해 주세요.$\r$\n$\r$\nMicrosoft Edge WebView2 Runtime is required to run FolderPilot.$\r$\nPlease connect to the Internet to download and install it."
  ${EndIf}
!macroend
