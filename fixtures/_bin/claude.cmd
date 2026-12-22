@echo off
rem Fake Claude Code for tests and screenshots. Same format as the real `claude --version` (checked with 2.1.348).
rem A session prints a recorded producer turn (fixtures/_transcripts/claude).
if "%~1"=="--version" (echo 2.1.0 ^(Claude Code^)) else (type "%~dp0..\_transcripts\claude\producer.jsonl")
