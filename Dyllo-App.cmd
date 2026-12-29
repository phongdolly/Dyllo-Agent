@echo off
setlocal
cd /d "%~dp0"
where pythonw >/dev/null 2>/dev/null
if %errorlevel%==0 (
  start "" pythonw "%~dp0dyllo_app.py"
) else (
  start "" pyw "%~dp0dyllo_app.py"
)
endlocal
