# AYO-RS

Ultra-lightweight native Rust (Win32) Windows desktop AI assistant inspired by `heyayo.com`.

- **Single native `.exe`**, zero Electron / zero WebView2.
- **Universal Providers** (switch live from the UI or `%APPDATA%\ayo-rs\config.json`):
  - **Claude Code** (`claude -p`)
  - **OpenCode** (`opencode run`)
  - **Antigravity** (`agy`)
  - **OmniRoute** (`http://localhost:20128/v1/chat/completions`)
  - **OpenAI-Compat** (Ollama, LM Studio, OpenRouter, vLLM, Gemini OpenAI endpoint, etc.)

## Features
- `Alt+Shift+S` — Silent Ask floating corner bar
- `Alt+Shift+A` — Ice-blue screen edge glow + quick open
- `Alt+Shift+C` — Crop screen region and attach to prompt
- `Alt+Shift+I` — Toggle Incognito Mode (pauses screen context & Lore Web logging)
- **Personalities**: Excited Inventor, Chill Smart, Lazy Sleepy
- **Proactive Mode**: Optional timer checking active window context
- **Lore Web**: Local memory stored at `%APPDATA%\ayo-rs\lore.json` (view/clear from tray menu)
- **Safe Actions ("with your OK")**: Commands emitted as `[[ACTION: powershell ...]]` require explicit confirmation dialog
- **Voice Replies**: Optional Windows SAPI TTS

## Build (Windows)
Requires **Visual Studio Build Tools 2022** with the **Windows 10/11 SDK** component installed (for `kernel32.lib`).

```powershell
cargo build --release
.\target\release\ayo-rs.exe
```
