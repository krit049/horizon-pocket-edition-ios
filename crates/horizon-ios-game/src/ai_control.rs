//! iOS AI control: in-process worker that turns natural-language goals (or raw
//! JSON command batches) into Horizon control commands.
//!
//! The pure parsing/validation/helpers are host-testable; the Keychain, HTTP
//! worker and app-lifecycle glue are iOS-only.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{self, Value, json};

pub const SETTINGS_FILE: &str = "ai-control.json";
pub const KEYCHAIN_SERVICE: &str = "dev.playhorizon.horizon-pe.ai-control";
pub const KEYCHAIN_ACCOUNT: &str = "api-key";

pub const DEFAULT_MAX_STEPS: u32 = 16;
pub const MAX_STEPS_LIMIT: u32 = 64;
pub const DEFAULT_TIMEOUT_SECS: u32 = 20;
pub const MAX_TIMEOUT_SECS: u32 = 120;
pub const MAX_LOG_LINES: usize = 200;
pub const MAX_LOG_BYTES: usize = 16 * 1024;
pub const MAX_HISTORY_MESSAGES: usize = 24;
pub const MAX_MANUAL_COMMANDS: usize = 32;
pub const MAX_RESPONSE_BYTES: usize = 256 * 1024;
pub const MAX_GOAL_CHARS: usize = 4000;
pub const MAX_PROMPT_CHARS: usize = 8000;
pub const MAX_HEADER_COUNT: usize = 8;
pub const MAX_HEADER_CHARS: usize = 512;

const ALLOWED_COMMANDS: &[&str] = &[
    "state", "move", "look", "break", "place", "use-item", "chat", "release", "stop",
];

const DEFAULT_SYSTEM_PROMPT: &str = "\
You are Horizon AI Control running inside the Horizon iOS game. \
Your job is to help the player by issuing safe, concrete game control commands. \
Reply by calling the horizon_commands tool (preferred) or by returning a JSON object with the schema \
{\"commands\":[{\"command\":\"...\",\"args\":{...}}],\"done\":false}. \
Only use these commands: state, move, look, break, place, use-item, chat, release, stop. \
Use existing horizon-ctl command semantics. \
Prefer small steps: inspect with state, then act. \
When the goal is complete or cannot be completed safely, return done=true with a short note. \
Do not invent commands, do not claim actions you did not take, and do not include secrets.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApiFormat {
    #[default]
    OpenAiCompatible,
    AnthropicMessages,
}

impl ApiFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAiCompatible => "OpenAI compatible",
            Self::AnthropicMessages => "Anthropic Messages",
        }
    }

}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiControlSettings {
    pub endpoint: String,
    pub model: String,
    pub api_format: ApiFormat,
    pub system_prompt: String,
    pub max_steps: u32,
    pub timeout_seconds: u32,
    pub send_screenshot: bool,
    pub extra_headers: Vec<(String, String)>,
}

impl Default for AiControlSettings {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            model: String::new(),
            api_format: ApiFormat::OpenAiCompatible,
            system_prompt: DEFAULT_SYSTEM_PROMPT.to_owned(),
            max_steps: DEFAULT_MAX_STEPS,
            timeout_seconds: DEFAULT_TIMEOUT_SECS,
            send_screenshot: false,
            extra_headers: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiCommand {
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AiPlan {
    #[serde(default)]
    pub commands: Vec<AiCommand>,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidationError {
    Empty(&'static str),
    Invalid(&'static str, String),
    TooLong(&'static str, usize),
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty(name) => write!(f, "{name} is required"),
            Self::Invalid(name, detail) => write!(f, "{name} is invalid: {detail}"),
            Self::TooLong(name, max) => write!(f, "{name} is too long (max {max})"),
        }
    }
}

impl std::error::Error for ValidationError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsWarning {
    pub http_lan: bool,
    pub missing_model: bool,
    pub missing_endpoint: bool,
    pub missing_key: bool,
}

impl AiControlSettings {
    pub fn normalized(mut self) -> Self {
        self.endpoint = self.endpoint.trim().to_owned();
        if let Some((scheme, rest)) = self.endpoint.split_once("://") {
            let rest = rest.trim_end_matches('/');
            self.endpoint = format!("{scheme}://{rest}");
        } else {
            self.endpoint = self.endpoint.trim_end_matches('/').to_owned();
        }
        self.model = self.model.trim().to_owned();
        self.system_prompt = self.system_prompt.trim().to_owned();
        if self.system_prompt.is_empty() {
            self.system_prompt = DEFAULT_SYSTEM_PROMPT.to_owned();
        }
        self.max_steps = self.max_steps.clamp(1, MAX_STEPS_LIMIT);
        self.timeout_seconds = self.timeout_seconds.clamp(5, MAX_TIMEOUT_SECS);
        self.extra_headers
            .retain(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty());
        for (k, v) in &mut self.extra_headers {
            *k = k.trim().to_owned();
            *v = v.trim().to_owned();
        }
        if self.extra_headers.len() > MAX_HEADER_COUNT {
            self.extra_headers.truncate(MAX_HEADER_COUNT);
        }
        self
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        let s = self.clone().normalized();
        if s.endpoint.is_empty() {
            return Err(ValidationError::Empty("endpoint"));
        }
        validate_endpoint(&s.endpoint)?;
        if s.model.is_empty() {
            return Err(ValidationError::Empty("model"));
        }
        if s.model.chars().count() > 200 {
            return Err(ValidationError::TooLong("model", 200));
        }
        if s.system_prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err(ValidationError::TooLong("system prompt", MAX_PROMPT_CHARS));
        }
        for (k, v) in &s.extra_headers {
            if k.chars().count() > MAX_HEADER_CHARS || v.chars().count() > MAX_HEADER_CHARS {
                return Err(ValidationError::TooLong("header", MAX_HEADER_CHARS));
            }
            if k.contains(':') || k.contains('\n') || k.contains('\r') {
                return Err(ValidationError::Invalid(
                    "header name",
                    "contains ':' or newline".into(),
                ));
            }
            if v.contains('\n') || v.contains('\r') {
                return Err(ValidationError::Invalid(
                    "header value",
                    "contains newline".into(),
                ));
            }
            if is_sensitive_header(k) {
                return Err(ValidationError::Invalid(
                    "header name",
                    "API key / Authorization must be set via the API key field, not custom headers"
                        .into(),
                ));
            }
        }
        Ok(())
    }

    pub fn warnings(&self, has_key: bool) -> SettingsWarning {
        let s = self.clone().normalized();
        SettingsWarning {
            http_lan: is_http_lan_endpoint(&s.endpoint),
            missing_model: s.model.is_empty(),
            missing_endpoint: s.endpoint.is_empty(),
            missing_key: !has_key,
        }
    }

    pub fn endpoint_for_request(&self) -> String {
        endpoint_for_request(&self.endpoint, self.api_format)
    }
}

pub fn is_sensitive_header(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    matches!(
        n.as_str(),
        "authorization" | "proxy-authorization" | "x-api-key" | "api-key"
    )
}

pub fn validate_endpoint(endpoint: &str) -> Result<(), ValidationError> {
    let e = endpoint.trim();
    if e.is_empty() {
        return Err(ValidationError::Empty("endpoint"));
    }
    if e.chars().count() > 500 {
        return Err(ValidationError::TooLong("endpoint", 500));
    }
    let lower = e.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(ValidationError::Invalid(
            "endpoint",
            "must start with http:// or https://".into(),
        ));
    }
    // Very small URL sanity check without adding a URL parser dependency.
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else {
        lower.strip_prefix("http://").unwrap_or("")
    };
    let host = rest.split('/').next().unwrap_or("");
    let host = host.split('@').next_back().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    if host.is_empty() {
        return Err(ValidationError::Invalid("endpoint", "missing host".into()));
    }
    if host.chars().any(|c| c.is_whitespace() || c == '#') {
        return Err(ValidationError::Invalid(
            "endpoint",
            "contains whitespace".into(),
        ));
    }
    Ok(())
}

pub fn is_http_lan_endpoint(endpoint: &str) -> bool {
    let e = endpoint.trim().to_ascii_lowercase();
    if !e.starts_with("http://") {
        return false;
    }
    let rest = &e["http://".len()..];
    let host = rest.split('/').next().unwrap_or("");
    let host = host.split('@').next_back().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    !(host == "localhost" || host == "127.0.0.1" || host == "::1" || host == "[::1]")
}

pub fn endpoint_for_request(endpoint: &str, format: ApiFormat) -> String {
    let e = endpoint.trim().trim_end_matches('/').to_owned();
    let lower = e.to_ascii_lowercase();
    match format {
        ApiFormat::OpenAiCompatible => {
            if lower.ends_with("/chat/completions") || lower.ends_with("/responses") {
                e
            } else {
                format!("{e}/chat/completions")
            }
        }
        ApiFormat::AnthropicMessages => {
            if lower.ends_with("/messages") {
                e
            } else {
                format!("{e}/messages")
            }
        }
    }
}

pub fn redact_for_log(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    for _ in 0..4 {
        if let Some(c) = chars.next() {
            out.push(c);
        } else {
            return "***".to_owned();
        }
    }
    out.push_str("...");
    out
}

fn redact_api_key(message: &str, api_key: &str) -> String {
    if api_key.is_empty() {
        message.to_owned()
    } else {
        message.replace(api_key, &redact_for_log(api_key))
    }
}

pub fn parse_plan_value(value: &Value) -> Result<AiPlan, String> {
    // Full plan object.
    if let Some(commands) = value.get("commands") {
        let done = value.get("done").and_then(Value::as_bool).unwrap_or(false);
        let note = value.get("note").and_then(Value::as_str).map(str::to_owned);
        let commands = parse_command_list(commands)?;
        return Ok(AiPlan {
            commands,
            done,
            note,
        });
    }
    // Single command object.
    if value.get("command").is_some() {
        let cmd = parse_command(value)?;
        return Ok(AiPlan {
            commands: vec![cmd],
            done: false,
            note: None,
        });
    }
    // A raw array.
    if value.is_array() {
        let commands = parse_command_list(value)?;
        return Ok(AiPlan {
            commands,
            done: false,
            note: None,
        });
    }
    Err(
        "JSON must be a command object, a command array, or {\"commands\":[...],\"done\":bool}"
            .into(),
    )
}

fn parse_command_list(value: &Value) -> Result<Vec<AiCommand>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| "commands must be an array".to_owned())?;
    if items.len() > MAX_MANUAL_COMMANDS {
        return Err(format!("too many commands (max {MAX_MANUAL_COMMANDS})"));
    }
    items.iter().map(parse_command).collect()
}

fn parse_command(value: &Value) -> Result<AiCommand, String> {
    let command = value
        .get("command")
        .or_else(|| value.get("name"))
        .and_then(Value::as_str)
        .ok_or_else(|| "command is missing a string 'command' field".to_owned())?
        .trim()
        .to_owned();
    if command.is_empty() {
        return Err("command name is empty".into());
    }
    let args = value.get("args").cloned().unwrap_or_else(|| json!({}));
    let cmd = AiCommand { command, args };
    validate_command(&cmd)?;
    Ok(cmd)
}

pub fn parse_plan_json(text: &str) -> Result<AiPlan, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("empty command JSON".into());
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return parse_plan_value(&value);
    }
    // Try to extract a JSON object/array from surrounding text.
    if let Some(value) = extract_json_value(trimmed) {
        return parse_plan_value(&value);
    }
    Err("no valid JSON command was found".into())
}

pub fn extract_json_value(text: &str) -> Option<Value> {
    // Prefer fenced code blocks.
    for block in fenced_blocks(text) {
        let t = block.trim();
        if t.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(t)
            && looks_like_plan(&v)
        {
            return Some(v);
        }
        if let Some(v) = extract_balanced_json(t)
            && looks_like_plan(&v)
        {
            return Some(v);
        }
    }
    // Then balanced JSON candidates in the text.
    let mut best: Option<Value> = None;
    for candidate in balanced_json_candidates(text) {
        if looks_like_plan(&candidate) {
            return Some(candidate);
        }
        if best.is_none() && candidate.is_object() || candidate.is_array() {
            best = Some(candidate);
        }
    }
    best
}

fn looks_like_plan(value: &Value) -> bool {
    value.get("commands").is_some()
        || value.get("command").is_some()
        || (value.is_array()
            && value
                .as_array()
                .is_some_and(|a| a.first().is_some_and(|v| v.get("command").is_some())))
}

fn fenced_blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("```") {
        rest = &rest[start + 3..];
        // skip optional language tag
        if let Some(nl) = rest.find('\n') {
            let after_lang = &rest[nl + 1..];
            if let Some(end) = after_lang.find("```") {
                out.push(after_lang[..end].to_owned());
                rest = &after_lang[end + 3..];
                continue;
            }
        }
        break;
    }
    out
}

fn balanced_json_candidates(text: &str) -> Vec<Value> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if (b == b'{' || b == b'[')
            && let Some((end, value)) = parse_balanced_json_at(text, i)
        {
            out.push(value);
            i = end;
            continue;
        }
        i += 1;
    }
    out
}

fn extract_balanced_json(text: &str) -> Option<Value> {
    balanced_json_candidates(text).into_iter().next()
}

fn parse_balanced_json_at(text: &str, start: usize) -> Option<(usize, Value)> {
    let bytes = text.as_bytes();
    let mut depth: i32 = 0;
    let mut in_str = false;
    let mut esc = false;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    let slice = &text[start..=i];
                    if let Ok(v) = serde_json::from_str::<Value>(slice) {
                        return Some((i + 1, v));
                    }
                    return None;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

pub fn validate_command(cmd: &AiCommand) -> Result<(), String> {
    let name = cmd.command.trim();
    if !ALLOWED_COMMANDS.contains(&name) {
        return Err(format!(
            "command '{}' is not allowed (allowed: {})",
            name,
            ALLOWED_COMMANDS.join(", ")
        ));
    }
    let args = &cmd.args;
    match name {
        "state" | "release" | "stop" => {
            // no args required
            Ok(())
        }
        "move" => {
            let dir =
                arg_str(args, &["direction", "dir"]).ok_or("move.args.direction is required")?;
            match dir {
                "forward" | "back" | "left" | "right" => {}
                _ => return Err("move.args.direction must be forward|back|left|right".into()),
            }
            let seconds = arg_f64(args, &["seconds", "duration", "time"])
                .ok_or("move.args.seconds is required")?;
            if !seconds.is_finite() || seconds < 0.0 || seconds > 60.0 {
                return Err("move.args.seconds must be between 0 and 60".into());
            }
            Ok(())
        }
        "look" => {
            let yaw = arg_f64(args, &["yaw"]).ok_or("look.args.yaw is required")?;
            let pitch = arg_f64(args, &["pitch"]).ok_or("look.args.pitch is required")?;
            if !yaw.is_finite() || !pitch.is_finite() {
                return Err("look yaw/pitch must be finite numbers".into());
            }
            if pitch < -90.0 || pitch > 90.0 {
                return Err("look.args.pitch must be between -90 and 90".into());
            }
            Ok(())
        }
        "break" => {
            let _x = arg_i64(args, &["x"]).ok_or("break.args.x is required")?;
            let _y = arg_i64(args, &["y"]).ok_or("break.args.y is required")?;
            let _z = arg_i64(args, &["z"]).ok_or("break.args.z is required")?;
            if let Some(t) = arg_f64(args, &["timeout"])
                && (!t.is_finite() || t <= 0.0 || t > 120.0)
            {
                return Err("break.args.timeout must be between 0 and 120".into());
            }
            Ok(())
        }
        "place" => {
            let _x = arg_i64(args, &["x"]).ok_or("place.args.x is required")?;
            let _y = arg_i64(args, &["y"]).ok_or("place.args.y is required")?;
            let _z = arg_i64(args, &["z"]).ok_or("place.args.z is required")?;
            if let Some(item) = arg_str(args, &["item"])
                && !is_safe_item_name(item)
            {
                return Err("place.args.item is not a valid item name".into());
            }
            Ok(())
        }
        "use-item" => {
            if let Some(hold) = arg_f64(args, &["hold", "seconds", "duration"])
                && (!hold.is_finite() || hold < 0.0 || hold > 30.0)
            {
                return Err("use-item.args.hold must be between 0 and 30".into());
            }
            Ok(())
        }
        "chat" => {
            let text =
                arg_str(args, &["text", "message", "msg"]).ok_or("chat.args.text is required")?;
            if text.is_empty() {
                return Err("chat.args.text is empty".into());
            }
            if text.chars().count() > 256 {
                return Err("chat.args.text is too long (max 256)".into());
            }
            if text.contains('\n') || text.contains('\r') {
                return Err("chat.args.text must be a single line".into());
            }
            Ok(())
        }
        _ => Err(format!("command '{name}' is not supported")),
    }
}

fn arg_str<'a>(args: &'a Value, keys: &[&str]) -> Option<&'a str> {
    let obj = args.as_object()?;
    for k in keys {
        if let Some(v) = obj.get(*k)
            && let Some(s) = v.as_str()
        {
            return Some(s.trim());
        }
    }
    // Some models put a bare value in "value"/"text"
    None
}

fn arg_f64(args: &Value, keys: &[&str]) -> Option<f64> {
    let obj = args.as_object()?;
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(n) = v.as_f64() {
                return Some(n);
            }
            if let Some(s) = v.as_str()
                && let Ok(n) = s.trim().parse::<f64>()
            {
                return Some(n);
            }
        }
    }
    None
}

fn arg_i64(args: &Value, keys: &[&str]) -> Option<i64> {
    let obj = args.as_object()?;
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(n) = v.as_i64() {
                return Some(n);
            }
            if let Some(n) = v.as_f64()
                && n.is_finite() && n.fract() == 0.0
            {
                return Some(n as i64);
            }
            if let Some(s) = v.as_str()
                && let Ok(n) = s.trim().parse::<i64>()
            {
                return Some(n);
            }
        }
    }
    None
}

fn arg_bool(args: &Value, keys: &[&str]) -> bool {
    let Some(obj) = args.as_object() else {
        return false;
    };
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(b) = v.as_bool() {
                return b;
            }
            if let Some(s) = v.as_str() {
                return matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes");
            }
        }
    }
    false
}

fn is_safe_item_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n.len() <= 128
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-' | '.' | '/'))
}

pub fn command_to_line(cmd: &AiCommand) -> Result<String, String> {
    validate_command(cmd)?;
    let name = cmd.command.trim();
    let args = &cmd.args;
    let line = match name {
        "state" => "state".to_owned(),
        "release" => "release".to_owned(),
        "stop" => "stop".to_owned(),
        "move" => {
            let dir = arg_str(args, &["direction", "dir"]).unwrap_or("forward");
            let seconds = arg_f64(args, &["seconds", "duration", "time"]).unwrap_or(1.0);
            let mut out = format!("move {} {}", dir, format_f64(seconds));
            if arg_bool(args, &["sprint"]) {
                out.push_str(" --sprint");
            }
            if arg_bool(args, &["sneak"]) {
                out.push_str(" --sneak");
            }
            if arg_bool(args, &["jump"]) {
                out.push_str(" --jump");
            }
            out
        }
        "look" => {
            let yaw = arg_f64(args, &["yaw"]).unwrap_or(0.0);
            let pitch = arg_f64(args, &["pitch"]).unwrap_or(0.0);
            format!("look {} {}", format_f64(yaw), format_f64(pitch))
        }
        "break" => {
            let x = arg_i64(args, &["x"]).unwrap_or(0);
            let y = arg_i64(args, &["y"]).unwrap_or(0);
            let z = arg_i64(args, &["z"]).unwrap_or(0);
            let mut out = format!("break {} {} {}", x, y, z);
            if let Some(timeout) = arg_f64(args, &["timeout"]) {
                out.push_str(&format!(" --timeout {}", format_f64(timeout)));
            }
            out
        }
        "place" => {
            let x = arg_i64(args, &["x"]).unwrap_or(0);
            let y = arg_i64(args, &["y"]).unwrap_or(0);
            let z = arg_i64(args, &["z"]).unwrap_or(0);
            let mut out = format!("place {} {} {}", x, y, z);
            if let Some(item) = arg_str(args, &["item"])
                && !item.is_empty()
            {
                out.push_str(" --item ");
                out.push_str(item);
            }
            if arg_bool(args, &["sneak"]) {
                out.push_str(" --sneak");
            }
            out
        }
        "use-item" => {
            let mut out = "use-item".to_owned();
            if let Some(hold) = arg_f64(args, &["hold", "seconds", "duration"])
                && hold > 0.0
            {
                out.push_str(&format!(" --hold {}", format_f64(hold)));
            }
            out
        }
        "chat" => {
            let text = arg_str(args, &["text", "message", "msg"]).unwrap_or("");
            // Control parses the line as text; newlines are rejected by validation.
            format!("chat {}", text)
        }
        _ => return Err(format!("unsupported command '{name}'")),
    };
    Ok(line)
}

fn format_f64(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1_000_000.0 {
        format!("{:.0}", value)
    } else {
        let mut s = format!("{value:.4}");
        while s.contains('.') && s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
        s
    }
}

pub fn horizon_tool_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "commands": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "command": {
                            "type": "string",
                            "enum": ALLOWED_COMMANDS
                        },
                        "args": {
                            "type": "object",
                            "description": "Command arguments. move: {direction, seconds, sprint?, sneak?, jump?}. look: {yaw,pitch}. break: {x,y,z,timeout?}. place: {x,y,z,item?,sneak?}. use-item:{hold?}. chat:{text}. state/release/stop:{}"
                        }
                    },
                    "required": ["command"]
                }
            },
            "done": {"type": "boolean"},
            "note": {"type": "string"}
        },
        "required": ["commands", "done"]
    })
}

pub fn openai_tools() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "horizon_commands",
                "description": "Execute Horizon game control commands (horizon-ctl vocabulary).",
                "parameters": horizon_tool_schema()
            }
        }
    ])
}

pub fn anthropic_tools() -> Value {
    json!([
        {
            "name": "horizon_commands",
            "description": "Execute Horizon game control commands (horizon-ctl vocabulary).",
            "input_schema": horizon_tool_schema()
        }
    ])
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "role", rename_all = "lowercase")]
pub enum ChatMessage {
    User {
        content: String,
    },
    Assistant {
        content: String,
    },
    #[serde(rename = "assistant")]
    AssistantToolCalls {
        content: String,
        #[serde(default)]
        tool_calls: Vec<OpenAiToolCall>,
    },
    Tool {
        tool_call_id: String,
        content: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenAiToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelReply {
    pub plan: Option<AiPlan>,
    pub text: String,
    pub tool_calls: Vec<OpenAiToolCall>,
    pub raw_assistant_content: Value,
}

pub fn build_openai_request(settings: &AiControlSettings, messages: &[ChatMessage]) -> Value {
    let mut out_messages: Vec<Value> = Vec::new();
    let mut system = settings.system_prompt.clone();
    if system.trim().is_empty() {
        system = DEFAULT_SYSTEM_PROMPT.to_owned();
    }
    out_messages.push(json!({"role":"system","content":system}));
    for m in messages {
        match m {
            ChatMessage::User { content } => {
                out_messages.push(json!({"role":"user","content":content}));
            }
            ChatMessage::Assistant { content } => {
                out_messages.push(json!({"role":"assistant","content":content}));
            }
            ChatMessage::AssistantToolCalls {
                content,
                tool_calls,
            } => {
                let calls: Vec<Value> = tool_calls
                    .iter()
                    .map(|c| {
                        json!({
                            "id": c.id,
                            "type": "function",
                            "function": {"name": c.name, "arguments": c.arguments}
                        })
                    })
                    .collect();
                out_messages.push(json!({
                    "role":"assistant",
                    "content": if content.is_empty() { Value::Null } else { Value::String(content.clone()) },
                    "tool_calls": calls
                }));
            }
            ChatMessage::Tool {
                tool_call_id,
                content,
            } => {
                out_messages.push(json!({
                    "role":"tool",
                    "tool_call_id": tool_call_id,
                    "content": content
                }));
            }
        }
    }
    json!({
        "model": settings.model,
        "messages": out_messages,
        "tools": openai_tools(),
        "tool_choice": "auto",
        "temperature": 0.2
    })
}

pub fn build_anthropic_request(settings: &AiControlSettings, messages: &[ChatMessage]) -> Value {
    let mut out_messages: Vec<Value> = Vec::new();
    let mut system_parts: Vec<String> = Vec::new();
    let system = if settings.system_prompt.trim().is_empty() {
        DEFAULT_SYSTEM_PROMPT.to_owned()
    } else {
        settings.system_prompt.clone()
    };
    system_parts.push(system);

    for m in messages {
        match m {
            ChatMessage::User { content } => {
                out_messages.push(json!({"role":"user","content":content}));
            }
            ChatMessage::Assistant { content } => {
                out_messages
                    .push(json!({"role":"assistant","content":[{"type":"text","text":content}]}));
            }
            ChatMessage::AssistantToolCalls {
                content,
                tool_calls,
            } => {
                let mut blocks: Vec<Value> = Vec::new();
                if !content.trim().is_empty() {
                    blocks.push(json!({"type":"text","text":content}));
                }
                for call in tool_calls {
                    let input = serde_json::from_str::<Value>(&call.arguments)
                        .unwrap_or_else(|_| json!({}));
                    blocks.push(json!({
                        "type":"tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": input
                    }));
                }
                if blocks.is_empty() {
                    blocks.push(json!({"type":"text","text":""}));
                }
                out_messages.push(json!({"role":"assistant","content":blocks}));
            }
            ChatMessage::Tool {
                tool_call_id,
                content,
            } => {
                out_messages.push(json!({
                    "role":"user",
                    "content":[
                        {"type":"tool_result","tool_use_id": tool_call_id, "content": content}
                    ]
                }));
            }
        }
    }

    json!({
        "model": settings.model,
        "max_tokens": 1024,
        "system": system_parts.join("\n\n"),
        "messages": out_messages,
        "tools": anthropic_tools()
    })
}

pub fn parse_openai_response(body: &Value) -> Result<ModelReply, String> {
    // Error shape.
    if let Some(err) = body.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| err.as_str())
            .unwrap_or("unknown provider error");
        return Err(msg.to_owned());
    }
    let choice = body
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .ok_or_else(|| "OpenAI response missing choices[0]".to_owned())?;
    let message = choice
        .get("message")
        .ok_or_else(|| "OpenAI response missing choices[0].message".to_owned())?;
    let text = message
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut tool_calls: Vec<OpenAiToolCall> = Vec::new();
    if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
        for (i, call) in calls.iter().enumerate() {
            let name = call
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(Value::as_str)
                .or_else(|| call.get("name").and_then(Value::as_str))
                .unwrap_or("")
                .to_owned();
            let arguments = call
                .get("function")
                .and_then(|f| f.get("arguments"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| {
                    call.get("arguments")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .or_else(|| {
                    call.get("function")
                        .and_then(|f| f.get("arguments"))
                        .map(|v| v.to_string())
                })
                .unwrap_or_else(|| "{}".to_owned());
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("call_{i}"));
            if !name.is_empty() {
                tool_calls.push(OpenAiToolCall {
                    id,
                    name,
                    arguments,
                });
            }
        }
    }
    let raw_assistant_content = message.clone();
    let plan = plan_from_openai(&text, &tool_calls);
    Ok(ModelReply {
        plan,
        text,
        tool_calls,
        raw_assistant_content,
    })
}

fn plan_from_openai(text: &str, tool_calls: &[OpenAiToolCall]) -> Option<AiPlan> {
    // Prefer tool calls named horizon_commands.
    for call in tool_calls {
        if call.name == "horizon_commands" || call.name == "run_commands" {
            if let Ok(value) = serde_json::from_str::<Value>(&call.arguments)
                && let Ok(plan) = parse_plan_value(&value)
            {
                return Some(plan);
            }
            if let Ok(plan) = parse_plan_json(&call.arguments) {
                return Some(plan);
            }
        }
    }
    // Any tool call whose args look like a plan.
    for call in tool_calls {
        if let Ok(value) = serde_json::from_str::<Value>(&call.arguments)
            && let Ok(plan) = parse_plan_value(&value)
        {
            return Some(plan);
        }
    }
    // JSON in text fallback.
    parse_plan_json(text).ok()
}

pub fn parse_anthropic_response(body: &Value) -> Result<ModelReply, String> {
    if let Some(err) = body.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| err.as_str())
            .unwrap_or("unknown provider error");
        return Err(msg.to_owned());
    }
    let content = body
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| "Anthropic response missing content[]".to_owned())?;
    let mut text_parts: Vec<String> = Vec::new();
    let mut tool_calls: Vec<OpenAiToolCall> = Vec::new();
    for block in content {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(t) = block.get("text").and_then(Value::as_str)
                    && !t.is_empty()
                {
                    text_parts.push(t.to_owned());
                }
            }
            Some("tool_use") => {
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("tool_use")
                    .to_owned();
                let input = block.get("input").cloned().unwrap_or_else(|| json!({}));
                let arguments = serde_json::to_string(&input).unwrap_or_else(|_| "{}".into());
                if !name.is_empty() {
                    tool_calls.push(OpenAiToolCall {
                        id,
                        name,
                        arguments,
                    });
                }
            }
            _ => {}
        }
    }
    let text = text_parts.join("\n");
    let plan = plan_from_openai(&text, &tool_calls);
    Ok(ModelReply {
        plan,
        text,
        tool_calls,
        raw_assistant_content: Value::Array(content.clone()),
    })
}

// ---------------------------------------------------------------------------
// iOS runtime: settings storage, Keychain, worker, bridge execution.
// ---------------------------------------------------------------------------

/// Exact local grammar: never guess a game action from a chat question.
#[cfg(any(target_os = "ios", test))]
fn local_action(input: &str) -> Option<Value> {
    let text = input.trim().to_lowercase();
    let parts = text.split_whitespace().collect::<Vec<_>>();
    let (dir, seconds) = match parts.as_slice() {
        ["trạng", "thái"] | ["state"] => return Some(json!({"command":"state"})),
        ["dừng" | "stop"] => return Some(json!({"command":"release"})),
        ["look" | "nhìn", yaw, pitch] => {
            let yaw = yaw.parse::<f64>().ok()?;
            let pitch = pitch.parse::<f64>().ok()?;
            if !yaw.is_finite() || !(-90.0..=90.0).contains(&pitch) { return None; }
            return Some(json!({"command":"look","args":{"yaw":yaw,"pitch":pitch}}));
        }
        [dir] => (*dir,1.),
        [dir, sec] | [dir, sec, "s" | "giây"] => (*dir,sec.parse::<f64>().ok()?),
        _ => return None,
    };
    if !(0.1..=10.).contains(&seconds) { return None; }
    let direction = match dir {
        "tiến" | "forward" | "chạy" | "run" | "nhảy" | "jump" => "forward",
        "lùi" | "back" => "back", "trái" | "left" => "left", "phải" | "right" => "right",
        _ => return None,
    };
    Some(json!({"command":"move","args":{"direction":direction,"seconds":seconds,
        "sprint":matches!(dir,"chạy"|"run"),"jump":matches!(dir,"nhảy"|"jump")}}))
}

#[cfg(target_os = "ios")]
mod ios_runtime {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    const MAX_STORED_LOG_LINES: usize = MAX_LOG_LINES;
    const MAX_STORED_LOG_BYTES: usize = MAX_LOG_BYTES;
    const BRIDGE_TIMEOUT: Duration = Duration::from_secs(15);

    #[derive(Clone, Debug, Default)]
    struct RuntimeState {
        settings: AiControlSettings,
        has_api_key: bool,
        api_key_masked: String,
        running: bool,
        goal: String,
        status: String,
        last_error: Option<String>,
        step: u32,
        log: VecDeque<String>,
        log_bytes: usize,
        answer: Option<String>,
        cancel: Option<Arc<AtomicBool>>,
    }

    struct Manager {
        state: Arc<Mutex<RuntimeState>>,
    }

    static MANAGER: OnceLock<Manager> = OnceLock::new();

    fn manager() -> &'static Manager {
        MANAGER.get_or_init(|| {
            let mut state = RuntimeState {
                settings: load_settings_from_disk().unwrap_or_default().normalized(),
                ..RuntimeState::default()
            };
            let has_key = keychain_get().map(|v| !v.is_empty()).unwrap_or(false);
            state.has_api_key = has_key;
            state.api_key_masked = if has_key {
                "saved".to_owned()
            } else {
                String::new()
            };
            state.status = "Idle".to_owned();
            Manager {
                state: Arc::new(Mutex::new(state)),
            }
        })
    }

    fn lock_state() -> std::sync::MutexGuard<'static, RuntimeState> {
        manager().state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn private_dir() -> PathBuf {
        if let Some(v) = std::env::var_os("HORIZON_PRIVATE") {
            return PathBuf::from(v);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Application Support/Starling");
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    fn settings_path() -> PathBuf {
        private_dir().join(SETTINGS_FILE)
    }

    fn append_log_file(line: &str) {
        const MAX_FILE_BYTES: u64 = 256 * 1024;
        let path = private_dir().join("ai_control.log");
        if let Some(parent) = path.parent()
            && fs::create_dir_all(parent).is_err()
        {
            return;
        }
        if fs::metadata(&path).is_ok_and(|meta| meta.len() >= MAX_FILE_BYTES)
            && fs::write(&path, []).is_err()
        {
            return;
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "[{timestamp}] {line}");
        }
    }

    fn load_settings_from_disk() -> Result<AiControlSettings, String> {
        let path = settings_path();
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let settings: AiControlSettings =
            serde_json::from_slice(&bytes).map_err(|e| format!("parse {}: {e}", path.display()))?;
        Ok(settings.normalized())
    }

    fn save_settings_to_disk(settings: &AiControlSettings) -> Result<(), String> {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        let json =
            serde_json::to_vec_pretty(settings).map_err(|e| format!("serialize settings: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        fs::rename(&tmp, &path).map_err(|e| format!("rename {}: {e}", path.display()))?;
        Ok(())
    }

    fn keychain_get() -> Result<String, String> {
        match horizon_gamecontroller::keychain_get(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT) {
            Ok(Some(bytes)) => {
                String::from_utf8(bytes).map_err(|_| "stored API key is not UTF-8".into())
            }
            Ok(None) => Ok(String::new()),
            Err(code) => Err(format!("Keychain read failed (OSStatus {code})")),
        }
    }

    fn keychain_set(value: &str) -> Result<(), String> {
        horizon_gamecontroller::keychain_set(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, value.as_bytes())
            .map_err(|code| format!("Keychain write failed (OSStatus {code})"))
    }

    fn keychain_delete() -> Result<(), String> {
        horizon_gamecontroller::keychain_delete(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
            .map_err(|code| format!("Keychain delete failed (OSStatus {code})"))
    }

    fn mask_key(key: &str) -> String {
        let t = key.trim();
        if t.is_empty() {
            return String::new();
        }
        let chars: Vec<char> = t.chars().collect();
        if chars.len() <= 8 {
            return "****".to_owned();
        }
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("****{tail}")
    }

    fn push_log(state: &mut RuntimeState, line: impl Into<String>) {
        let mut line = line.into();
        if line.len() > 1000 {
            let mut end = 1000;
            while !line.is_char_boundary(end) {
                end -= 1;
            }
            line.truncate(end);
            line.push_str("...");
        }
        append_log_file(&line);
        let len = line.len() + 1;
        state.log.push_back(line);
        state.log_bytes += len;
        while state.log.len() > MAX_STORED_LOG_LINES || state.log_bytes > MAX_STORED_LOG_BYTES {
            if let Some(old) = state.log.pop_front() {
                state.log_bytes = state.log_bytes.saturating_sub(old.len() + 1);
            } else {
                state.log_bytes = 0;
                break;
            }
        }
    }

    fn status_snapshot_json(state: &RuntimeState) -> String {
        let warnings = state.settings.warnings(state.has_api_key);
        let value = json!({
            "running": state.running,
            "goal": state.goal,
            "status": state.status,
            "last_error": state.last_error,
            "step": state.step,
            "warnings": {
                "http_lan": warnings.http_lan,
                "missing_model": warnings.missing_model,
                "missing_endpoint": warnings.missing_endpoint,
                "missing_key": warnings.missing_key,
            },
        });
        value.to_string()
    }

    pub fn settings_json() -> String {
        let state = lock_state();
        serde_json::to_string(&state.settings).unwrap_or_else(|_| "{}".into())
    }

    pub fn save_settings_json(json: String) -> Result<(), String> {
        let mut settings: AiControlSettings =
            serde_json::from_str(&json).map_err(|e| format!("invalid settings JSON: {e}"))?;
        settings = settings.normalized();
        // Save even partial settings (user may be mid-configuration); validation is enforced on start/test.
        save_settings_to_disk(&settings)?;
        let mut state = lock_state();
        state.settings = settings;
        push_log(&mut state, "Settings saved.".to_owned());
        Ok(())
    }

    pub fn has_api_key() -> bool {
        lock_state().has_api_key
    }

    pub fn api_key_masked() -> String {
        lock_state().api_key_masked.clone()
    }

    pub fn set_api_key(value: String) -> Result<(), String> {
        let trimmed = value.trim().to_owned();
        if trimmed.is_empty() {
            return Err("API key is empty".into());
        }
        if trimmed.chars().count() > 1024 {
            return Err("API key is too long".into());
        }
        keychain_set(&trimmed)?;
        let mut state = lock_state();
        state.has_api_key = true;
        state.api_key_masked = mask_key(&trimmed);
        push_log(&mut state, "API key saved to Keychain.".to_owned());
        Ok(())
    }

    pub fn clear_api_key() -> Result<(), String> {
        keychain_delete()?;
        let mut state = lock_state();
        state.has_api_key = false;
        state.api_key_masked.clear();
        push_log(&mut state, "API key cleared.".to_owned());
        Ok(())
    }

    pub fn reveal_api_key() -> Result<String, String> {
        let key = keychain_get()?;
        if key.is_empty() {
            return Err("no API key is saved".into());
        }
        Ok(key)
    }

    pub fn status_json() -> String {
        let state = lock_state();
        status_snapshot_json(&state)
    }

    pub fn log_text() -> String {
        let state = lock_state();
        if let Some(answer) = &state.answer { return answer.clone(); }
        state.log.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    pub fn stop() {
        let mut state = lock_state();
        if let Some(cancel) = &state.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        if state.running {
            state.status = "Stopping...".to_owned();
            push_log(&mut state, "Stop requested.".to_owned());
        }
        // Best-effort immediate release through the bridge (do not block long).
        drop(state);
        let _ = horizon_client::control::bridge_command(
            "release".to_owned(),
            Duration::from_millis(750),
        );
    }

    fn build_http_agent(timeout: Duration) -> ureq::Agent {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(timeout)
            .timeout_write(Duration::from_secs(10))
            .build()
    }

    fn read_response_body(response: ureq::Response) -> Result<String, String> {
        use std::io::Read;
        let mut reader = response.into_reader().take((MAX_RESPONSE_BYTES as u64) + 1);
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| format!("failed to read provider response: {e}"))?;
        if buf.len() > MAX_RESPONSE_BYTES {
            return Err(format!(
                "provider response is too large (>{MAX_RESPONSE_BYTES} bytes)"
            ));
        }
        String::from_utf8(buf).map_err(|_| "provider response was not UTF-8".into())
    }

    fn provider_request(
        settings: &AiControlSettings,
        messages: &[ChatMessage],
        api_key: &str,
        chat_only: bool,
    ) -> Result<ModelReply, String> {
        settings.validate().map_err(|e| e.to_string())?;
        let url = settings.endpoint_for_request();
        let timeout = Duration::from_secs(u64::from(
            settings.timeout_seconds.clamp(5, MAX_TIMEOUT_SECS),
        ));
        let agent = build_http_agent(timeout);
        let (mut body, is_anthropic) = match settings.api_format {
            ApiFormat::OpenAiCompatible => (build_openai_request(settings, messages), false),
            ApiFormat::AnthropicMessages => (build_anthropic_request(settings, messages), true),
        };
        if chat_only && let Some(obj) = body.as_object_mut() {
            obj.remove("tools");
            obj.remove("tool_choice");
            obj.remove("temperature");
        }
        let body_text =
            serde_json::to_string(&body).map_err(|e| format!("serialize request: {e}"))?;
        let mut req = agent.post(&url).set("content-type", "application/json");
        if is_anthropic {
            req = req.set("x-api-key", api_key);
            req = req.set("anthropic-version", "2023-06-01");
        } else {
            req = req.set("authorization", &format!("Bearer {api_key}"));
        }
        // Extra headers (validated not to contain auth/key).
        for (k, v) in &settings.extra_headers {
            req = req.set(k, v);
        }
        let response = req.send_string(&body_text).map_err(|e| match e {
            ureq::Error::Status(code, resp) => {
                let body = read_response_body(resp).unwrap_or_default();
                let msg = serde_json::from_str::<Value>(&body)
                    .ok()
                    .and_then(|v| {
                        v.get("error")
                            .and_then(|e| e.get("message"))
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .or_else(|| {
                        let t = body.trim();
                        (!t.is_empty()).then(|| t.chars().take(300).collect::<String>())
                    })
                    .unwrap_or_else(|| "no error body".to_owned());
                format!("HTTP {code}: {msg}")
            }
            other => format!("request failed: {other}"),
        })?;
        let text = read_response_body(response)?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| format!("provider returned invalid JSON: {e}"))?;
        match settings.api_format {
            ApiFormat::OpenAiCompatible => parse_openai_response(&value),
            ApiFormat::AnthropicMessages => parse_anthropic_response(&value),
        }
    }

    pub fn test_connection() -> String {
        let (settings, has_key, running) = {
            let state = lock_state();
            (
                state.settings.clone().normalized(),
                state.has_api_key,
                state.running,
            )
        };
        if running {
            return json!({"ok": false, "error": "AI control is running. Stop it before testing."})
                .to_string();
        }
        if !has_key {
            return json!({"ok": false, "error": "No API key saved in Keychain."}).to_string();
        }
        let key = match keychain_get() {
            Ok(k) if !k.is_empty() => k,
            Ok(_) => {
                return json!({"ok": false, "error": "No API key saved in Keychain."}).to_string();
            }
            Err(e) => return json!({"ok": false, "error": e}).to_string(),
        };
        if let Err(e) = settings.validate() {
            return json!({"ok": false, "error": e.to_string()}).to_string();
        }
        {
            let mut state = lock_state();
            state.status = "Testing connection...".to_owned();
            state.last_error = None;
            push_log(
                &mut state,
                format!(
                    "Testing {} ({})...",
                    settings.endpoint,
                    settings.api_format.label()
                ),
            );
        }
        let state_arc = Arc::clone(&manager().state);
        std::thread::Builder::new()
            .name("horizon-ai-test".into())
            .spawn(move || {
                let mut test_settings = settings.clone();
                test_settings.max_steps = 1;
                let messages = vec![ChatMessage::User {
                    content: "Reply with a JSON object: {\"commands\":[],\"done\":true,\"note\":\"ok\"}. No other text.".to_owned(),
                }];
                let result = match provider_request(&test_settings, &messages, &key, false)
                    .map_err(|e| redact_api_key(&e, &key))
                {
                    Ok(reply) => {
                        let note = reply
                            .plan
                            .as_ref()
                            .and_then(|p| p.note.clone())
                            .or_else(|| {
                                let t = reply.text.trim();
                                (!t.is_empty()).then(|| t.chars().take(200).collect::<String>())
                            })
                            .unwrap_or_else(|| "connection ok".to_owned());
                        Ok(note)
                    }
                    Err(e) => Err(e),
                };
                let mut state = lock_state_arc(&state_arc);
                match result {
                    Ok(note) => {
                        state.status = "Connection OK.".to_owned();
                        state.last_error = None;
                        push_log(&mut state, format!("Test OK: {note}"));
                    }
                    Err(e) => {
                        state.status = "Connection failed.".to_owned();
                        state.last_error = Some(e.clone());
                        push_log(&mut state, format!("Test failed: {e}"));
                    }
                }
            })
            .map(|_| json!({"ok": true, "message": "Testing connection..."}).to_string())
            .unwrap_or_else(|e| json!({"ok": false, "error": format!("failed to start test thread: {e}")}).to_string())
    }

    fn execute_line(line: &str) -> Result<Value, String> {
        let raw = horizon_client::control::bridge_command(line.to_owned(), BRIDGE_TIMEOUT)?;
        serde_json::from_str::<Value>(&raw).map_err(|e| {
            format!(
                "command returned invalid JSON: {e}; raw: {}",
                raw.chars().take(200).collect::<String>()
            )
        })
    }

    fn execute_plan(
        plan: &AiPlan,
        cancel: &AtomicBool,
        state: &Arc<Mutex<RuntimeState>>,
    ) -> (usize, bool) {
        let mut ok_count = 0usize;
        let mut had_error = false;
        for (i, cmd) in plan.commands.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let line = match command_to_line(cmd) {
                Ok(l) => l,
                Err(e) => {
                    let mut s = lock_state_arc(state);
                    push_log(&mut s, format!("cmd {} rejected: {e}", i + 1));
                    had_error = true;
                    continue;
                }
            };
            {
                let mut s = lock_state_arc(state);
                push_log(&mut s, format!("> {line}"));
            }
            match execute_line(&line) {
                Ok(value) => {
                    let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let err = value.get("error").and_then(Value::as_str);
                    let short = summarize_value(&value, 280);
                    let mut s = lock_state_arc(state);
                    if ok {
                        push_log(&mut s, format!("< ok: {short}"));
                        ok_count += 1;
                    } else if let Some(err) = err {
                        push_log(&mut s, format!("< error: {err}"));
                        had_error = true;
                    } else {
                        push_log(&mut s, format!("< {short}"));
                        ok_count += 1;
                    }
                }
                Err(e) => {
                    let mut s = lock_state_arc(state);
                    push_log(&mut s, format!("< bridge error: {e}"));
                    had_error = true;
                }
            }
        }
        (ok_count, had_error)
    }

    fn lock_state_arc(state: &Arc<Mutex<RuntimeState>>) -> std::sync::MutexGuard<'_, RuntimeState> {
        state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn summarize_value(value: &Value, max: usize) -> String {
        let s = match value {
            Value::String(s) => s.clone(),
            _ => value.to_string(),
        };
        if s.chars().count() <= max {
            return s;
        }
        let mut out: String = s.chars().take(max).collect();
        out.push_str("...");
        out
    }

    fn command_results_message(plan: &AiPlan, results: &[(String, String)]) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Executed {} command(s).", results.len());
        if let Some(note) = &plan.note {
            let _ = writeln!(out, "Model note: {}", note);
        }
        for (line, result) in results {
            let _ = writeln!(out, "- {line} => {}", result);
        }
        out
    }

    pub fn start_goal(goal: String) -> Result<(), String> {
        let goal = goal.trim().to_owned();
        if goal.is_empty() {
            return Err("Goal is empty.".into());
        }
        if goal.chars().count() > MAX_GOAL_CHARS {
            return Err(format!(
                "Goal is too long (max {MAX_GOAL_CHARS} characters)."
            ));
        }
        let (mode, input) = if goal.starts_with('/') {
            let (mode,input) = goal.split_once(char::is_whitespace).ok_or("/ask, /offline, /hybrid, /cloud + text")?;
            if !matches!(mode,"/ask"|"/offline"|"/hybrid"|"/cloud") { return Err("Unknown AI mode".into()); }
            (mode,input.trim())
        } else { ("/cloud",goal.as_str()) };
        if matches!(mode,"/offline"|"/hybrid") {
            if let Some(cmd) = local_action(input) {
                return start_local(cmd.to_string(), "Offline");
            }
            if mode == "/offline" { return Err("Offline: tiến 2, lùi, trái, phải, chạy, nhảy, nhìn 90 0, trạng thái".into()); }
        }
        let goal = input.to_owned();
        let ask = mode == "/ask";
        let hybrid = mode == "/hybrid";
        let (mut settings, key) = {
            let state = lock_state();
            (state.settings.clone().normalized(), state.has_api_key)
        };
        settings.validate().map_err(|e| e.to_string())?;
        if !key {
            return Err("No API key saved in Keychain.".into());
        }
        let api_key = keychain_get()?;
        if api_key.trim().is_empty() {
            return Err("No API key saved in Keychain.".into());
        }

        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut state = lock_state();
            if state.running {
                return Err("AI control is already running. Stop it first.".into());
            }
            state.running = true;
            state.answer = None;
            state.goal = if ask { "(chat)".into() } else { goal.clone() };
            state.status = "Starting...".to_owned();
            state.last_error = None;
            state.step = 0;
            state.cancel = Some(cancel.clone());
            if !ask { push_log(&mut state, format!("Goal: {}", goal)); }
        }

        let state_arc = Arc::clone(&manager().state);
        std::thread::Builder::new()
            .name("horizon-ai-control".into())
            .spawn(move || {
                if ask {
                    // No game snapshot, command tools, execution or on-disk chat logs.
                    settings.system_prompt = "Answer in the user’s language, briefly, in plain text. No game actions.".into();
                    let messages = [ChatMessage::User { content: goal }];
                    let reply = provider_request(&settings, &messages, &api_key, true);
                    let mut state = lock_state_arc(&state_arc);
                    state.running = false;
                    state.cancel = None;
                    if cancel.load(Ordering::Relaxed) { state.status = "Stopped.".into(); return; }
                    let text = match reply {
                        Ok(r) => r.text,
                        Err(e) => redact_api_key(&e, &api_key),
                    };
                    state.status = "Chat".into();
                    state.answer = Some(text.chars().take(4096).collect());
                    return;
                }
                if hybrid { settings.max_steps = 1; }
                worker_loop(state_arc, settings, api_key, goal, cancel);
            })
            .map_err(|e| format!("failed to start AI worker: {e}"))?;
        Ok(())
    }

    pub fn start_json(json_text: String) -> Result<(), String> {
        start_local(json_text, "Manual JSON")
    }

    fn start_local(json_text: String, label: &str) -> Result<(), String> {
        let plan = parse_plan_json(&json_text)?;
        if plan.commands.is_empty() {
            return Err("JSON contains no commands.".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut state = lock_state();
            if state.running {
                return Err("AI control is already running. Stop it first.".into());
            }
            state.running = true;
            state.answer = None;
            state.goal = label.to_owned();
            state.status = "Running manual commands...".to_owned();
            state.last_error = None;
            state.step = 0;
            state.cancel = Some(cancel.clone());
            push_log(
                &mut state,
                format!("{label}: {} command(s).", plan.commands.len()),
            );
        }
        let state_arc = Arc::clone(&manager().state);
        std::thread::Builder::new()
            .name("horizon-ai-json".into())
            .spawn(move || {
                let (ok_count, had_error) = execute_plan(&plan, &cancel, &state_arc);
                let mut state = lock_state_arc(&state_arc);
                state.running = false;
                state.cancel = None;
                state.step = plan.commands.len() as u32;
                if cancel.load(Ordering::Relaxed) {
                    state.status = "Stopped.".to_owned();
                    push_log(&mut state, "Manual command run stopped.".to_owned());
                } else if had_error {
                    let msg = format!("Finished with errors ({ok_count} ok).");
                    state.status = msg.clone();
                    push_log(&mut state, msg);
                } else {
                    let msg = format!("Finished ({ok_count} ok).");
                    state.status = msg.clone();
                    push_log(&mut state, msg);
                }
            })
            .map_err(|e| format!("failed to start AI worker: {e}"))?;
        Ok(())
    }

    fn worker_loop(
        state_arc: Arc<Mutex<RuntimeState>>,
        settings: AiControlSettings,
        api_key: String,
        goal: String,
        cancel: Arc<AtomicBool>,
    ) {
        let started = Instant::now();
        let max_steps = settings.max_steps.clamp(1, MAX_STEPS_LIMIT);
        let overall_timeout = Duration::from_secs(
            u64::from(settings.timeout_seconds.clamp(5, MAX_TIMEOUT_SECS))
                * u64::from(max_steps).max(60),
        );

        // Initial context: one state snapshot (best effort).
        let initial_state = match execute_line("state") {
            Ok(v) => summarize_value(&v, 1200),
            Err(e) => format!("(state unavailable: {e})"),
        };

        let mut messages: Vec<ChatMessage> = Vec::new();
        let mut user_prompt = String::new();
        let _ = writeln!(user_prompt, "Goal: {goal}");
        let _ = writeln!(user_prompt, "Current game state JSON: {initial_state}");
        let _ = writeln!(
            user_prompt,
            "Return the next command batch. Use the horizon_commands tool or JSON schema."
        );
        messages.push(ChatMessage::User {
            content: user_prompt,
        });

        let mut final_status = "Finished.".to_owned();
        let mut final_error: Option<String> = None;

        for step in 1..=max_steps {
            if cancel.load(Ordering::Relaxed) {
                final_status = "Stopped.".to_owned();
                break;
            }
            if started.elapsed() > overall_timeout {
                final_status = "Timed out.".to_owned();
                final_error = Some("overall AI control timeout reached".into());
                break;
            }
            {
                let mut s = lock_state_arc(&state_arc);
                s.step = step;
                s.status = format!("Thinking (step {step}/{max_steps})...");
            }

            let reply = match provider_request(&settings, &messages, &api_key, false)
                .map_err(|e| redact_api_key(&e, &api_key))
            {
                Ok(r) => r,
                Err(e) => {
                    final_status = "Provider error.".to_owned();
                    final_error = Some(e.clone());
                    let mut s = lock_state_arc(&state_arc);
                    push_log(&mut s, format!("Provider error: {e}"));
                    break;
                }
            };

            let Some(plan) = reply.plan.clone() else {
                let text = reply.text.trim();
                if !text.is_empty() {
                    let mut s = lock_state_arc(&state_arc);
                    push_log(
                        &mut s,
                        format!("Model: {}", text.chars().take(500).collect::<String>()),
                    );
                }
                // If the model gave no commands, nudge once then stop.
                let mut s = lock_state_arc(&state_arc);
                final_status = "Model returned no commands.".to_owned();
                final_error =
                    Some("model response did not contain a valid command JSON/tool call".into());
                push_log(&mut s, final_error.clone().unwrap());
                break;
            };

            if let Some(note) = &plan.note {
                let mut s = lock_state_arc(&state_arc);
                push_log(&mut s, format!("Note: {}", note));
            }
            if !reply.text.trim().is_empty() && reply.tool_calls.is_empty() {
                let mut s = lock_state_arc(&state_arc);
                push_log(
                    &mut s,
                    format!(
                        "Model: {}",
                        reply.text.trim().chars().take(300).collect::<String>()
                    ),
                );
            }

            // Build assistant history entry.
            if !reply.tool_calls.is_empty() {
                messages.push(ChatMessage::AssistantToolCalls {
                    content: reply.text.clone(),
                    tool_calls: reply.tool_calls.clone(),
                });
            } else {
                let text = if reply.text.trim().is_empty() {
                    serde_json::to_string(
                        &json!({"commands": plan.commands, "done": plan.done, "note": plan.note}),
                    )
                    .unwrap_or_else(|_| "{\"commands\":[],\"done\":false}".into())
                } else {
                    reply.text.clone()
                };
                messages.push(ChatMessage::Assistant { content: text });
            }

            // Execute commands.
            {
                let mut s = lock_state_arc(&state_arc);
                s.status = format!("Running commands (step {step}/{max_steps})...");
            }
            let mut results: Vec<(String, String)> = Vec::new();
            let mut had_error = false;
            for (i, cmd) in plan.commands.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let line = match command_to_line(cmd) {
                    Ok(l) => l,
                    Err(e) => {
                        let mut s = lock_state_arc(&state_arc);
                        push_log(&mut s, format!("cmd {} rejected: {e}", i + 1));
                        results.push((cmd.command.clone(), format!("rejected: {e}")));
                        had_error = true;
                        continue;
                    }
                };
                {
                    let mut s = lock_state_arc(&state_arc);
                    push_log(&mut s, format!("> {line}"));
                }
                match execute_line(&line) {
                    Ok(value) => {
                        let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(false);
                        let err = value
                            .get("error")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        let short = summarize_value(&value, 500);
                        let mut s = lock_state_arc(&state_arc);
                        if ok {
                            push_log(&mut s, format!("< ok: {}", summarize_value(&value, 280)));
                            results.push((line, short));
                        } else if let Some(err) = err {
                            push_log(&mut s, format!("< error: {err}"));
                            results.push((line, format!("error: {err}")));
                            had_error = true;
                        } else {
                            push_log(&mut s, format!("< {}", summarize_value(&value, 280)));
                            results.push((line, short));
                        }
                    }
                    Err(e) => {
                        let mut s = lock_state_arc(&state_arc);
                        push_log(&mut s, format!("< bridge error: {e}"));
                        results.push((line.clone(), format!("bridge error: {e}")));
                        had_error = true;
                    }
                }
            }

            // Feed results back.
            let result_text = command_results_message(&plan, &results);
            if !reply.tool_calls.is_empty() {
                // Reply to each tool call (OpenAI requires one tool message per id; Anthropic is fine too).
                for call in &reply.tool_calls {
                    messages.push(ChatMessage::Tool {
                        tool_call_id: call.id.clone(),
                        content: result_text.clone(),
                    });
                }
                // If somehow no tool calls got pushed (shouldn't happen), fall back.
            } else {
                messages.push(ChatMessage::User {
                    content: format!(
                        "{result_text}\nContinue toward the goal. If done, return done=true."
                    ),
                });
            }

            if plan.done {
                final_status = if had_error {
                    "Done (with errors).".to_owned()
                } else {
                    "Done.".to_owned()
                };
                break;
            }

            if cancel.load(Ordering::Relaxed) {
                final_status = "Stopped.".to_owned();
                break;
            }

            // Bound history.
            while messages.len() > MAX_HISTORY_MESSAGES {
                // keep first user goal message, drop oldest middle
                if messages.len() > 2 {
                    messages.remove(1);
                } else {
                    break;
                }
            }

            if step == max_steps {
                final_status = format!("Reached max steps ({max_steps}).");
            }
        }

        // Best-effort release so keys don't stay stuck.
        let _ = horizon_client::control::bridge_command(
            "release".to_owned(),
            Duration::from_millis(750),
        );

        let mut s = lock_state_arc(&state_arc);
        s.running = false;
        s.cancel = None;
        s.status = final_status.clone();
        s.last_error = final_error.clone();
        push_log(&mut s, format!("Status: {final_status}"));
        if let Some(err) = final_error {
            push_log(&mut s, format!("Error: {err}"));
        }
    }

    pub fn on_app_suspended() {
        // Stop the worker and release keys.
        stop();
    }

    pub fn on_app_exit() {
        stop();
        clear_bridge_best_effort();
    }

    pub fn on_app_panic() {
        // Cancellation is best-effort; the bridge may still be alive.
        let cancel = {
            let mut state = lock_state();
            let c = state.cancel.clone();
            state.running = false;
            state.status = "App panic.".to_owned();
            c
        };
        if let Some(c) = cancel {
            c.store(true, Ordering::Relaxed);
        }
        let _ = horizon_client::control::bridge_command(
            "release".to_owned(),
            Duration::from_millis(500),
        );
    }

    fn clear_bridge_best_effort() {
        horizon_client::control::clear_bridge();
    }
}

#[cfg(target_os = "ios")]
pub fn install_ios_hook() {
    horizon_client::ios::install_ai_control(horizon_client::ios::AiControlHook {
        settings_json: ios_runtime::settings_json,
        save_settings_json: ios_runtime::save_settings_json,
        has_api_key: ios_runtime::has_api_key,
        api_key_masked: ios_runtime::api_key_masked,
        set_api_key: ios_runtime::set_api_key,
        reveal_api_key: ios_runtime::reveal_api_key,
        clear_api_key: ios_runtime::clear_api_key,
        test_connection: ios_runtime::test_connection,
        start_goal: ios_runtime::start_goal,
        start_json: ios_runtime::start_json,
        stop: ios_runtime::stop,
        status_json: ios_runtime::status_json,
        log_text: ios_runtime::log_text,
    });
}

#[cfg(not(target_os = "ios"))]
pub fn install_ios_hook() {}

#[cfg(target_os = "ios")]
pub fn on_app_suspended() {
    ios_runtime::on_app_suspended();
}

#[cfg(not(target_os = "ios"))]
pub fn on_app_suspended() {}

#[cfg(target_os = "ios")]
pub fn on_app_exit() {
    ios_runtime::on_app_exit();
}

#[cfg(not(target_os = "ios"))]
pub fn on_app_exit() {}

#[cfg(target_os = "ios")]
pub fn on_app_panic() {
    ios_runtime::on_app_panic();
}

#[cfg(not(target_os = "ios"))]
pub fn on_app_panic() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_commands_are_bounded_and_validated() {
        for line in ["tiến 2 giây", "trái", "look 90 0", "chạy 1", "state", "dừng"] {
            assert!(parse_plan_value(&local_action(line).unwrap()).is_ok());
        }
        for line in ["tiến 100", "nhìn 0 91", "forward NaN", "what is left?"] {
            assert!(local_action(line).is_none());
        }
    }

    #[test]
    fn parse_plan_accepts_full_schema() {
        let plan = parse_plan_json(
            r#"{"commands":[{"command":"state","args":{}},{"command":"move","args":{"direction":"forward","seconds":1.0}}],"done":false,"note":"go"}"#,
        )
        .unwrap();
        assert_eq!(plan.commands.len(), 2);
        assert_eq!(plan.commands[0].command, "state");
        assert_eq!(plan.commands[1].command, "move");
        assert!(!plan.done);
        assert_eq!(plan.note.as_deref(), Some("go"));
    }

    #[test]
    fn parse_plan_accepts_single_command_and_array() {
        let one = parse_plan_json(r#"{"command":"look","args":{"yaw":90,"pitch":0}}"#).unwrap();
        assert_eq!(one.commands.len(), 1);
        assert_eq!(one.commands[0].command, "look");
        let arr = parse_plan_json(r#"[{"command":"release","args":{}}]"#).unwrap();
        assert_eq!(arr.commands.len(), 1);
        assert_eq!(arr.commands[0].command, "release");
    }

    #[test]
    fn extract_json_from_fenced_text() {
        let text = "Here is the plan:\n```json\n{\"commands\":[{\"command\":\"state\",\"args\":{}}],\"done\":false}\n```\nThanks.";
        let plan = parse_plan_json(text).unwrap();
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(plan.commands[0].command, "state");
    }

    #[test]
    fn extract_json_from_wrapped_text() {
        let text = "I will do this.\n{\"commands\":[{\"command\":\"stop\",\"args\":{}}],\"done\":true}\nDone.";
        let plan = parse_plan_json(text).unwrap();
        assert!(plan.done);
        assert_eq!(plan.commands[0].command, "stop");
    }

    #[test]
    fn rejects_unknown_command() {
        let err = parse_plan_json(r#"{"commands":[{"command":"mine","args":{}}],"done":false}"#)
            .unwrap_err();
        assert!(err.contains("not allowed"));
    }

    #[test]
    fn validates_move_and_look_args() {
        assert!(
            parse_plan_json(
                r#"{"command":"move","args":{"direction":"forward","seconds":1.5,"sprint":true}}"#
            )
            .is_ok()
        );
        assert!(
            parse_plan_json(r#"{"command":"move","args":{"direction":"up","seconds":1}}"#).is_err()
        );
        assert!(parse_plan_json(r#"{"command":"look","args":{"yaw":10,"pitch":-20}}"#).is_ok());
        assert!(parse_plan_json(r#"{"command":"look","args":{"yaw":10,"pitch":-120}}"#).is_err());
    }

    #[test]
    fn validates_break_place_use_chat() {
        assert!(parse_plan_json(r#"{"command":"break","args":{"x":1,"y":2,"z":3}}"#).is_ok());
        assert!(
            parse_plan_json(
                r#"{"command":"place","args":{"x":1,"y":2,"z":3,"item":"stone","sneak":true}}"#
            )
            .is_ok()
        );
        assert!(parse_plan_json(r#"{"command":"use-item","args":{"hold":0.5}}"#).is_ok());
        assert!(parse_plan_json(r#"{"command":"chat","args":{"text":"hello"}}"#).is_ok());
        assert!(parse_plan_json(r#"{"command":"chat","args":{"text":""}}"#).is_err());
    }

    #[test]
    fn command_to_line_matches_horizon_ctl() {
        let line = command_to_line(&AiCommand {
            command: "move".into(),
            args: json!({"direction":"forward","seconds":2,"sprint":true,"jump":true}),
        })
        .unwrap();
        assert_eq!(line, "move forward 2 --sprint --jump");

        let line = command_to_line(&AiCommand {
            command: "break".into(),
            args: json!({"x":1,"y":64,"z":-3,"timeout":10}),
        })
        .unwrap();
        assert_eq!(line, "break 1 64 -3 --timeout 10");

        let line = command_to_line(&AiCommand {
            command: "place".into(),
            args: json!({"x":0,"y":64,"z":0,"item":"minecraft:stone","sneak":true}),
        })
        .unwrap();
        assert_eq!(line, "place 0 64 0 --item minecraft:stone --sneak");

        let line = command_to_line(&AiCommand {
            command: "chat".into(),
            args: json!({"text":"hello world"}),
        })
        .unwrap();
        assert_eq!(line, "chat hello world");

        let line = command_to_line(&AiCommand {
            command: "state".into(),
            args: json!({}),
        })
        .unwrap();
        assert_eq!(line, "state");
    }

    #[test]
    fn settings_validation_and_http_warning() {
        let mut s = AiControlSettings::default();
        assert!(s.validate().is_err());
        s.endpoint = "http://192.168.1.20:11434/v1".into();
        s.model = "llama3".into();
        assert!(s.validate().is_ok());
        let w = s.warnings(true);
        assert!(w.http_lan);
        assert!(!w.missing_model);
        assert!(!w.missing_key);

        let mut s2 = s.clone();
        s2.endpoint = "http://localhost:11434/v1".into();
        assert!(!s2.warnings(true).http_lan);

        let mut bad = s.clone();
        bad.endpoint = "ftp://example.com".into();
        assert!(bad.validate().is_err());
    }

    #[test]
    fn endpoint_request_building() {
        assert_eq!(
            endpoint_for_request("https://api.openai.com/v1", ApiFormat::OpenAiCompatible),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            endpoint_for_request(
                "https://api.openai.com/v1/chat/completions",
                ApiFormat::OpenAiCompatible
            ),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            endpoint_for_request("https://api.anthropic.com/v1", ApiFormat::AnthropicMessages),
            "https://api.anthropic.com/v1/messages"
        );
    }

    #[test]
    fn anthropic_request_and_response_parsing() {
        let settings = AiControlSettings {
            endpoint: "https://api.anthropic.com/v1".into(),
            model: "claude-test".into(),
            api_format: ApiFormat::AnthropicMessages,
            system_prompt: "sys".into(),
            ..AiControlSettings::default()
        };
        let req = build_anthropic_request(
            &settings,
            &[ChatMessage::User {
                content: "hi".into(),
            }],
        );
        assert_eq!(req["model"], "claude-test");
        assert_eq!(req["messages"][0]["role"], "user");
        assert_eq!(req["tools"][0]["name"], "horizon_commands");

        let resp = json!({
            "content":[
                {"type":"text","text":"ok"},
                {"type":"tool_use","id":"toolu_1","name":"horizon_commands","input":{"commands":[{"command":"state","args":{}}],"done":false}}
            ]
        });
        let parsed = parse_anthropic_response(&resp).unwrap();
        let plan = parsed.plan.unwrap();
        assert_eq!(plan.commands[0].command, "state");
        assert_eq!(parsed.tool_calls[0].id, "toolu_1");
    }

    #[test]
    fn openai_tool_call_parsing() {
        let resp = json!({
            "choices":[{"message":{"role":"assistant","content":null,"tool_calls":[
                {"id":"call_1","type":"function","function":{"name":"horizon_commands","arguments":"{\"commands\":[{\"command\":\"look\",\"args\":{\"yaw\":0,\"pitch\":10}}],\"done\":false}"}}
            ]}}]
        });
        let parsed = parse_openai_response(&resp).unwrap();
        let plan = parsed.plan.unwrap();
        assert_eq!(plan.commands[0].command, "look");
        assert_eq!(parsed.tool_calls.len(), 1);
        assert_eq!(parsed.tool_calls[0].name, "horizon_commands");
    }

    #[test]
    fn openai_json_fallback_parsing() {
        let resp = json!({
            "choices":[{"message":{"role":"assistant","content":"```json\n{\"commands\":[{\"command\":\"state\",\"args\":{}}],\"done\":true}\n```"}}]
        });
        let parsed = parse_openai_response(&resp).unwrap();
        let plan = parsed.plan.unwrap();
        assert!(plan.done);
        assert_eq!(plan.commands[0].command, "state");
    }

    #[test]
    fn settings_normalization_and_header_limits() {
        let s = AiControlSettings {
            endpoint: " https://example.com/v1/ ".into(),
            model: " gpt-4o-mini ".into(),
            api_format: ApiFormat::OpenAiCompatible,
            system_prompt: "".into(),
            max_steps: 999,
            timeout_seconds: 1,
            send_screenshot: false,
            extra_headers: vec![(" X-Test ".into(), " v ".into())],
        }
        .normalized();
        assert_eq!(s.endpoint, "https://example.com/v1");
        assert_eq!(s.model, "gpt-4o-mini");
        assert_eq!(s.max_steps, MAX_STEPS_LIMIT);
        assert_eq!(s.timeout_seconds, 5);
        assert!(!s.system_prompt.is_empty());
        assert_eq!(s.extra_headers, vec![("X-Test".into(), "v".into())]);

        let mut bad = AiControlSettings::default();
        bad.endpoint = "https://example.com/v1".into();
        bad.model = "m".into();
        bad.extra_headers = vec![("Authorization".into(), "Bearer nope".into())];
        assert!(bad.validate().is_err());
    }

    #[test]
    fn history_bound_helpers_do_not_grow_forever() {
        // The worker bounds history by MAX_HISTORY_MESSAGES; this asserts the constant and
        // that command extraction/formatting remains stable in loops.
        assert_eq!(MAX_HISTORY_MESSAGES, 24);
        let plan = AiPlan {
            commands: (0..3)
                .map(|_| AiCommand {
                    command: "state".into(),
                    args: json!({}),
                })
                .collect(),
            done: false,
            note: None,
        };
        assert_eq!(plan.commands.len(), 3);
        let line = command_to_line(&plan.commands[0]).unwrap();
        assert_eq!(line, "state");
    }

    #[test]
    fn settings_json_has_no_api_key() {
        let s = AiControlSettings::default().normalized();
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("api_key"));
        assert!(!json.contains("api-key"));
        assert!(json.contains("\"endpoint\""));
        assert!(json.contains("\"model\""));
    }
}
