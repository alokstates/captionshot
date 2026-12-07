@echo off
rem ============================================================================
rem  CaptionShot - build the Windows installer.  Double-click, or run in cmd.
rem  Result: dist\CaptionShot-Setup-2.0.0.exe
rem  Needs: Rust (https://rustup.rs). Inno Setup is installed for you if missing.
rem ============================================================================
setlocal EnableExtensions
cd /d "%~dp0"
set "VER=2.0.0"

echo.
echo [1/4] Finding Rust...
where cargo >nul 2>&1 || (
  echo   Rust not found. Install it from https://rustup.rs, then run this again.
  goto :fail
)
cargo --version

echo.
echo [2/4] Running the tests and building the app ^(first build takes a few minutes^)...
cargo test --release --quiet || goto :fail
cargo build --release || goto :fail
if not exist "target\release\CaptionShot.exe" (
  echo   The build finished but CaptionShot.exe is missing.
  goto :fail
)

echo.
echo [3/4] Self-test of the built app...
del "%TEMP%\captionshot_selftest.txt" >nul 2>&1
start "" /wait "target\release\CaptionShot.exe" --selftest
set "RC=%ERRORLEVEL%"
if not exist "%TEMP%\captionshot_selftest.txt" (
  echo   The app did not start ^(no self-test report^). Exit code %RC%.
  goto :fail
)
type "%TEMP%\captionshot_selftest.txt"
echo.
if not "%RC%"=="0" goto :fail

echo.
echo [4/4] Building the installer with Inno Setup...
set "ISCC="
for %%P in ("%ProgramFiles%\Inno Setup 7\ISCC.exe" "%LocalAppData%\Programs\Inno Setup 7\ISCC.exe" "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" "%ProgramFiles%\Inno Setup 6\ISCC.exe" "%LocalAppData%\Programs\Inno Setup 6\ISCC.exe") do (
  if not defined ISCC if exist %%P set "ISCC=%%~P"
)
if not defined ISCC for /f "delims=" %%I in ('where iscc 2^>nul') do if not defined ISCC set "ISCC=%%I"
if not defined ISCC (
  echo   Inno Setup not found - installing it with winget...
  winget install --id JRSoftware.InnoSetup.7 -e -s winget --silent --accept-package-agreements --accept-source-agreements
  for %%P in ("%ProgramFiles%\Inno Setup 7\ISCC.exe" "%LocalAppData%\Programs\Inno Setup 7\ISCC.exe") do (
    if not defined ISCC if exist %%P set "ISCC=%%~P"
  )
)
if not defined ISCC (
  echo   Could not find Inno Setup. Install it from https://jrsoftware.org/isdl.php and run this again.
  echo   ^(The app itself is ready: target\release\CaptionShot.exe^)
  goto :fail
)
"%ISCC%" /Q "packaging\CaptionShot.iss" || goto :fail
if not exist "dist\CaptionShot-Setup-%VER%.exe" (
  echo   Inno Setup finished but the installer is missing.
  goto :fail
)

echo.
echo  DONE:  dist\CaptionShot-Setup-%VER%.exe
echo  Double-click it to install. Windows may say "Windows protected your PC" because the
echo  installer is not code-signed: click "More info" ^> "Run anyway".
rem CI is set on GitHub Actions: nobody is there to press a key or look at Explorer.
if not defined CI explorer /select,"dist\CaptionShot-Setup-%VER%.exe"
echo.
if not defined CI pause
exit /b 0

:fail
echo.
echo  BUILD FAILED - see the message above. Nothing was installed.
echo.
if not defined CI pause
exit /b 1
