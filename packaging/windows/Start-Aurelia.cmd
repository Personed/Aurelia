@echo off
set "AURELIA_DIR=%~dp0"
start "Aurelia" "%AURELIA_DIR%aurelia-gui.exe" %*
