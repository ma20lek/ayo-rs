use crate::config::{AppConfig, ProviderConfig, ProviderKind};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct AskRequest {
    pub prompt: String,
    pub screen_context: Option<String>,
    pub lore_summary: Option<String>,
    pub crop_path: Option<String>,
    pub crop_base64_bmp: Option<String>,
}

pub fn build_full_prompt(cfg: &AppConfig, req: &AskRequest) -> String {
    let mut parts = Vec::new();
    parts.push(cfg.personality.system_prompt().to_string());
    parts.push(
        "When suggesting a Windows PC action (opening an app, running a command, deleting/sending), emit it as [[ACTION: powershell command]] so the user can approve it first."
            .to_string(),
    );
    if let Some(ctx) = &req.screen_context {
        if !ctx.trim().is_empty() {
            parts.push(format!("Active window: {}", ctx));
        }
    }
    if let Some(path) = &req.crop_path {
        parts.push(format!("User cropped screen region saved at: {}", path));
    }
    if let Some(lore) = &req.lore_summary {
        if !lore.trim().is_empty() {
            parts.push(format!("Recent local memory (Lore Web):\n{}", lore));
        }
    }
    parts.push(format!("User request: {}", req.prompt));
    parts.join("\n\n")
}

pub fn send(cfg: &AppConfig, req: &AskRequest) -> Result<String, String> {
    let kind = cfg.active_provider;
    let pcfg = cfg.provider_config(kind);
    let full_prompt = build_full_prompt(cfg, req);

    match kind {
        ProviderKind::ClaudeCode | ProviderKind::OpenCode | ProviderKind::Antigravity => {
            call_cli(kind, pcfg, &full_prompt)
        }
        ProviderKind::OmniRoute | ProviderKind::OpenAiCompat => {
            call_openai_compat(kind, cfg, pcfg, &full_prompt, req.crop_base64_bmp.as_deref())
        }
    }
}

fn resolve_command(cmd: &str) -> String {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &format!("(Get-Command '{}' -ErrorAction SilentlyContinue).Source", trimmed.replace('\'', "")),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    trimmed.to_string()
}

fn call_cli(kind: ProviderKind, pcfg: &ProviderConfig, prompt: &str) -> Result<String, String> {
    let raw_cmd = if pcfg.command.trim().is_empty() {
        kind.default_command()
    } else {
        pcfg.command.trim()
    };
    let resolved = resolve_command(raw_cmd);
    let args: Vec<&str> = pcfg.extra_args.split_whitespace().collect();

    let is_ps1 = resolved.to_lowercase().ends_with(".ps1");
    let is_cmd = resolved.to_lowercase().ends_with(".cmd") || resolved.to_lowercase().ends_with(".bat");

    let mut command = if is_ps1 {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &resolved]);
        c
    } else if is_cmd {
        let mut c = Command::new("cmd");
        c.args(["/C", &resolved]);
        c
    } else {
        Command::new(&resolved)
    };

    for a in &args {
        command.arg(a);
    }
    if !pcfg.model.trim().is_empty() {
        match kind {
            ProviderKind::ClaudeCode => {
                command.args(["--model", pcfg.model.trim()]);
            }
            ProviderKind::OpenCode => {
                command.args(["-m", pcfg.model.trim()]);
            }
            _ => {}
        }
    }
    command.arg(prompt);
    command.creation_flags(CREATE_NO_WINDOW);

    let out = command.output().map_err(|e| {
        format!(
            "Failed to run {} ('{}'): {}. Check Settings > Providers.",
            kind.label(),
            raw_cmd,
            e
        )
    })?;

    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();

    if out.status.success() {
        if !stdout.is_empty() {
            Ok(stdout)
        } else if !stderr.is_empty() {
            Ok(stderr)
        } else {
            Ok("(Empty response)".to_string())
        }
    } else {
        Err(format!(
            "{} exited with {}: {}",
            kind.label(),
            out.status,
            if stderr.is_empty() { stdout } else { stderr }
        ))
    }
}

fn call_openai_compat(
    kind: ProviderKind,
    cfg: &AppConfig,
    pcfg: &ProviderConfig,
    prompt: &str,
    crop_b64: Option<&str>,
) -> Result<String, String> {
    let endpoint = if pcfg.endpoint.trim().is_empty() {
        kind.default_endpoint()
    } else {
        pcfg.endpoint.trim()
    };
    let model = if pcfg.model.trim().is_empty() {
        kind.default_model()
    } else {
        pcfg.model.trim()
    };

    let user_content: Value = if let Some(b64) = crop_b64 {
        json!([
            { "type": "text", "text": prompt },
            { "type": "image_url", "image_url": { "url": format!("data:image/bmp;base64,{}", b64) } }
        ])
    } else {
        json!(prompt)
    };

    let body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": cfg.personality.system_prompt() },
            { "role": "user", "content": user_content }
        ],
        "temperature": 0.4
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(60))
        .build();
    let mut req = agent
        .post(endpoint)
        .set("Content-Type", "application/json");
    if !pcfg.api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", pcfg.api_key.trim()));
    }

    let resp = req
        .send_json(body)
        .map_err(|e| format!("{} request failed ({}): {}", kind.label(), endpoint, e))?;
    let val: Value = resp
        .into_json()
        .map_err(|e| format!("Invalid JSON from {}: {}", kind.label(), e))?;

    if let Some(text) = val["choices"][0]["message"]["content"].as_str() {
        return Ok(text.trim().to_string());
    }
    if let Some(text) = val["choices"][0]["text"].as_str() {
        return Ok(text.trim().to_string());
    }
    if let Some(text) = val["output_text"].as_str() {
        return Ok(text.trim().to_string());
    }
    Err(format!("Unexpected response from {}: {}", kind.label(), val))
}
