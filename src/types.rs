use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::{ReadableStream, WritableStream};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebContainerConfig {
    pub workdir_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnOptions {
    pub terminal: Option<TerminalOptions>,
    pub env: Option<std::collections::HashMap<String, String>>,
    pub cwd: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalOptions {
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub input: WritableStream,
    pub output: ReadableStream,
    pub exit: js_sys::Promise,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSystemEntry {
    pub name: String,
    pub path: String,
    pub is_file: bool,
    pub is_directory: bool,
    pub size: Option<u64>,
    pub modified: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchOptions {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_content: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WatchEventType {
    AddFile,
    Change,
    RemoveFile,
    AddDir,
    RemoveDir,
    UpdateDirectory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchEvent {
    pub event_type: WatchEventType,
    pub path: String,
    pub buffer: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortEvent {
    pub port: u16,
    pub event_type: PortEventType,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PortEventType {
    Open,
    Close,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessResizeOptions {
    pub cols: u32,
    pub rows: u32,
}

// Error types
#[derive(Debug, thiserror::Error)]
pub enum WebContainerError {
    #[error("Process not found: {0}")]
    ProcessNotFound(String),
    #[error("File not found: {0}")]
    FileNotFound(String),
    #[error("Directory not found: {0}")]
    DirectoryNotFound(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Invalid path: {0}")]
    InvalidPath(String),
    #[error("Process spawn failed: {0}")]
    ProcessSpawnFailed(String),
    #[error("File system error: {0}")]
    FileSystemError(String),
    #[error("Network error: {0}")]
    NetworkError(String),
    #[error("Internal error: {0}")]
    InternalError(String),
}

impl From<WebContainerError> for JsValue {
    fn from(error: WebContainerError) -> Self {
        js_sys::Error::new(&error.to_string()).into()
    }
}
