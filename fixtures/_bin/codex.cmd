@echo off
rem Fake Codex for tests and screenshots. Same format as the real `codex --version` (checked with 0.178.0).
rem A login makes `auth.json`. A session prints a recorded producer turn (fixtures/_transcripts/codex).
if "%~1"=="--version" goto version
if "%~2"=="status" goto status
if "%~1"=="login" goto login
type "%~dp0..\_transcripts\codex\producer.jsonl"
exit /b 0
:version
echo codex-cli 0.178.0
exit /b 0
:status
if exist "%CODEX_HOME%\auth.json" exit /b 0
exit /b 1
:login
echo {}> "%CODEX_HOME%\auth.json"
exit /b 0
