@echo off
net session >nul 2>&1
if %errorLevel% neq 0 (
    echo Requesting Administrator privileges...
    powershell -Command "Start-Process cmd -ArgumentList '/c \"%~dpnx0\"' -Verb RunAs"
    exit /b
)

set "ROOT_DIR=%~dp0.."
set "DRIVER_64=%ROOT_DIR%\assets\driver\obs-virtualcam-module64.dll"
set "CAM_NAME=USB2.0 HD UVC WebCam"
set "CLSID={A3FCE0F5-3493-419F-958A-ABA1250EC20B}"
set "CAT_INSTANCE=SOFTWARE\Classes\CLSID\{860BB310-5D01-11d0-BD3B-00A0C911CE86}\Instance\%CLSID%"
set "CAT_INSTANCE_32=SOFTWARE\WOW6432Node\Classes\CLSID\{860BB310-5D01-11d0-BD3B-00A0C911CE86}\Instance\%CLSID%"

echo [*] Applying disguise and linking bundled driver in HKLM...
reg add "HKLM\%CAT_INSTANCE%" /v "FriendlyName" /t REG_SZ /d "%CAM_NAME%" /f >nul
reg add "HKLM\SOFTWARE\Classes\CLSID\%CLSID%" /ve /t REG_SZ /d "%CAM_NAME%" /f >nul
if exist "%DRIVER_64%" (
    reg add "HKLM\SOFTWARE\Classes\CLSID\%CLSID%\InprocServer32" /ve /t REG_SZ /d "%DRIVER_64%" /f >nul
)

reg add "HKLM\%CAT_INSTANCE_32%" /v "FriendlyName" /t REG_SZ /d "%CAM_NAME%" /f >nul
reg add "HKLM\SOFTWARE\WOW6432Node\Classes\CLSID\%CLSID%" /ve /t REG_SZ /d "%CAM_NAME%" /f >nul

echo [SUCCESS] Virtual camera disguised in HKEY_LOCAL_MACHINE as '%CAM_NAME%'.
pause

