@echo off
setlocal
cd /d "%~dp0"
where pythonw >nul 2>nul
if %errorlevel%==0 (
  start "" pythonw "%~dp0dyllo_app.py"
) else (
  start "" pyw "%~dp0dyllo_app.py"
)
endlocal
