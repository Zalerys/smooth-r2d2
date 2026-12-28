@echo off
rem Compile le fork smooth-r2d2 sur la tour (branche r2d2). Journal : C:\r2d2-smooth\build.log, fin = FINI.
set LOG=C:\r2d2-smooth\build.log
echo %TIME% debut > %LOG%
set PATH=%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd;%PATH%
if not exist C:\r2d2-smooth\src\.git (
  git clone -q -b r2d2 https://github.com/Zalerys/smooth-r2d2 C:\r2d2-smooth\src >> %LOG% 2>&1
) else (
  git -C C:\r2d2-smooth\src fetch -q origin >> %LOG% 2>&1
  git -C C:\r2d2-smooth\src reset -q --hard origin/r2d2 >> %LOG% 2>&1
)
cd /d C:\r2d2-smooth\src
git log --oneline -1 >> %LOG% 2>&1
cargo build --release -p smooth-shell -p r2d2-panneau >> %LOG% 2>&1
echo build: %ERRORLEVEL% >> %LOG%
echo %TIME% FINI >> %LOG%
