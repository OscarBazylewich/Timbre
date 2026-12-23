@echo off
rem For you: makes Timbre's installer, releases\Timbre Setup <version>.exe. It needs Rust, Node.js 26 and Inno Setup 6
rem (README.md says where to get them). The version is in rust\app\Cargo.toml.
cd /d "%~dp0rust"
cargo run -p check --release -- installer %*
echo.
pause
