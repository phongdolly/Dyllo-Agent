@echo off
setlocal
where python >nul 2>nul
if %errorlevel%==0 (
  python "%~dp0dyllo.py" %*
) else (
  py "%~dp0dyllo.py" %*
)
endlocal
