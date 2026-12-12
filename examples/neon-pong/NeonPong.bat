@echo off
setlocal
set "GAME_HTML=%~dp0neon_pong.html"
where msedge >nul 2>nul
if %ERRORLEVEL%==0 (
  start "" msedge --app="file:///%GAME_HTML:\=/%" --window-size=840,560
) else (
  start "" "%GAME_HTML%"
)
