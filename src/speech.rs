use std::os::windows::process::CommandExt;
use std::process::Command;
use std::thread;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn speak_async(text: String) {
    let cleaned = text
        .replace('\'', " ")
        .replace('\r', " ")
        .replace('\n', " ");
    let clipped: String = cleaned.chars().take(420).collect();
    if clipped.trim().is_empty() {
        return;
    }
    thread::spawn(move || {
        let script = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = 1; $s.Speak('{}')",
            clipped
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    });
}
