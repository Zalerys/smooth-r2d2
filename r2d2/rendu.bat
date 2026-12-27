@echo off
rem Rendus du fork avec les données d'exemple (fausse journée de render.rs).
set EXE=C:\r2d2-smooth\src\target\release\smooth.exe
set SMOOTH_HOME=C:\r2d2-smooth\rendu-home
%EXE% --render bar C:\r2d2-smooth\f-bar.png > C:\r2d2-smooth\rendu.log 2>&1
%EXE% --render widget-r2d2 C:\r2d2-smooth\f-r2d2.png >> C:\r2d2-smooth\rendu.log 2>&1
