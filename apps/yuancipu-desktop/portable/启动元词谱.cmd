@echo off
setlocal
chcp 65001 >nul
title 元词谱便携环境检查
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0检查运行环境.ps1" -Launch
if errorlevel 1 (
  echo.
  echo 元词谱没有启动。请按上方中文提示处理后重试。
  pause
)
endlocal
