@echo off
rem SPDX-License-Identifier: GPL-3.0-or-later
rem build.cmd <x86|x64> <output folder>: the stand-in dinput8.dll and xinput1_3.dll (standin.c)
setlocal
set VCVARS=
for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath`) do set VCVARS=%%i\VC\Auxiliary\Build\vcvarsall.bat
set ARCH=x64
if "%1"=="x86" set ARCH=x64_x86
call "%VCVARS%" %ARCH% >nul || exit /b 1
if not exist "%~2" mkdir "%~2"
cl /nologo /LD /O1 /MT /W3 "%~dp0standin.c" /Fo"%~2\\" /Fe"%~2\dinput8.dll" /link /DEF:"%~dp0dinput8.def" dxguid.lib ole32.lib uuid.lib || exit /b 1
cl /nologo /LD /O1 /MT /W3 "%~dp0standin.c" /Fo"%~2\\" /Fe"%~2\xinput1_3.dll" /link /DEF:"%~dp0xinput1_3.def" dxguid.lib ole32.lib uuid.lib || exit /b 1
