@echo off
rem Spike S6: the owner's one look (DECISION.md, "The owner's look"). Starts the test build on your own screen
rem with its steps in its main window. Nothing else starts: no tray icon, no hotkey, no sound of its own; its web
rem view keeps its data in target\look here. It needs the test build: run "cargo build" in this folder first.
setlocal
set "HERE=%~dp0"
set "APP=%HERE%target\debug\s6-app.exe"
if not exist "%APP%" (
  echo The test build isn't there yet: run "cargo build" in %HERE% first.
  pause
  exit /b 1
)
set "S6_WORK=%HERE%target\look"
if not exist "%S6_WORK%\temp" mkdir "%S6_WORK%\temp"
set "TEMP=%S6_WORK%\temp"
set "TMP=%S6_WORK%\temp"
rem (no inherited WebView2 setting may change its browser)
set "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="
set "WEBVIEW2_USER_DATA_FOLDER="
set "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER="
set "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE="
start "" "%APP%" --look
