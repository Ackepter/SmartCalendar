@echo off
setlocal
pushd "%~dp0" || goto directory_error

if not exist "target\release\smart-calendar.exe" (
    where cargo.exe >nul 2>&1
    if errorlevel 1 set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    cargo.exe build --release --locked --target-dir target
    if errorlevel 1 goto launch_error
)

start "" "%CD%\target\release\smart-calendar.exe"
if errorlevel 1 goto launch_error
popd
exit /b 0

:launch_error
popd
echo Could not build or start SmartCalendar. Check the error above.
pause
exit /b 1

:directory_error
echo Could not open the SmartCalendar project directory.
pause
exit /b 1
