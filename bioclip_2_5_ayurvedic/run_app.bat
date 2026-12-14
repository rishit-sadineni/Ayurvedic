@echo off
cd /d "%~dp0"
start "" http://127.0.0.1:7860
python app.py --host 127.0.0.1 --port 7860
pause
