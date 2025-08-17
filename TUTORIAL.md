# Building a Rust WebContainer from Scratch: A Complete Tutorial

## Table of Contents

1. [Introduction to WebAssembly and WASI](#introduction)
2. [Project Overview](#project-overview)
3. [Setting Up the Development Environment](#setup)
4. [Step 1: Project Structure and Dependencies](#step1)
5. [Step 2: Core Types and Error Handling](#step2)
6. [Step 3: Virtual File System Implementation](#step3)
7. [Step 4: Process Management](#step4)
8. [Step 5: File Watching System](#step5)
9. [Step 6: Port Monitoring](#step6)
10. [Step 7: Main WebContainer Integration](#step7)
11. [Step 8: JavaScript Bindings](#step8)
12. [Step 9: Building and Testing](#step9)
13. [Step 10: Integration with Web Applications](#step10)
14. [Advanced Concepts and Optimizations](#advanced)
15. [Troubleshooting and Debugging](#troubleshooting)

## Introduction to WebAssembly and WASI {#introduction}

### What is WebAssembly (WASM)?

WebAssembly is a binary instruction format that runs in web browsers at near-native speed. It allows you to run code written in languages like Rust, C++, and Go directly in the browser.

**Key Benefits:**

- **Performance**: Near-native execution speed
- **Language Agnostic**: Write in Rust, C++, Go, etc.
- **Security**: Sandboxed execution environment
- **Portability**: Runs on any platform with a WASM runtime

### What is WASI (WebAssembly System Interface)?

WASI is a modular system interface for WebAssembly that provides access to system resources like:

- File system operations
- Network access
- Process management
- Environment variables

**Why WASI Matters:**

- Enables WebAssembly to interact with the host system
- Provides standardized APIs for system operations
- Allows running server-side code in WebAssembly

### How WebContainer Works

A WebContainer is a virtualized environment that runs inside a web browser, providing:

- **Virtual File System**: In-memory file storage
- **Process Management**: Spawn and control processes
- **Network Access**: Port monitoring and management
- **Real-time Updates**: File watching and event system

## Project Overview {#project-overview}

Our Rust WebContainer will provide:

1. **Virtual File System**: Complete file system emulation
2. **Process Management**: Spawn and control processes
3. **File Watching**: Real-time file system monitoring
4. **Port Monitoring**: Network port tracking
5. **Event System**: Comprehensive event handling
6. **JavaScript API**: Easy integration with web applications

## Setting Up the Development Environment {#setup}

### Prerequisites

1. **Install Rust**:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source ~/.cargo/env
   ```

2. **Install wasm-pack**:

   ```bash
   cargo install wasm-pack
   ```

3. **Add WebAssembly target**:

   ```bash
   rustup target add wasm32-unknown-unknown
   ```

4. **Install Node.js** (for testing):
   ```bash
   # Using nvm (recommended)
   curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.39.0/install.sh | bash
   nvm install 18
   nvm use 18
   ```

### Project Structure

```
rust-webcontainer/
├── src/
│   ├── lib.rs          # Main WebContainer implementation
│   ├── types.rs        # Type definitions and error handling
│   ├── fs.rs           # Virtual file system
│   ├── process.rs      # Process management
│   ├── watcher.rs      # File system watching
│   └── ports.rs        # Port monitoring
├── js-wrapper.js       # JavaScript API wrapper
├── build.sh           # Build script
├── Cargo.toml         # Rust dependencies
└── README.md          # Project documentation
```

## Step 1: Project Structure and Dependencies {#step1}

### Create the Project

```bash
# Create a new Rust project
cargo new rust-webcontainer
cd rust-webcontainer

# Initialize git
git init
```

### Configure Cargo.toml

Create `Cargo.toml` with all necessary dependencies:

```toml
[package]
name = "rust-webcontainer"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
# WebAssembly bindings
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
js-sys = "0.3"
web-sys = { version = "0.3", features = [
    "console",
    "WebSocket",
    "MessageEvent",
    "CloseEvent",
    "BinaryType",
    "Blob",
    "File",
    "FileReader",
    "ReadableStream",
    "WritableStream",
    "TransformStream",
    "Response",
    "Request",
    "RequestInit",
    "RequestMode",
    "Headers",
    "WorkerGlobalScope",
    "Worker",
    "MessagePort",
    "DedicatedWorkerGlobalScope",
    "SharedWorkerGlobalScope",
    "ServiceWorkerGlobalScope",
    "Window",
    "Document",
    "Element",
    "Node",
    "NodeList",
    "HtmlElement",
    "Event",
    "EventTarget",
    "CustomEvent",
    "AbortSignal",
    "AbortController"
] }

# Async runtime
tokio = { version = "1.0", features = ["full"] }
async-trait = "0.1"

# File system operations
walkdir = "2.4"
notify = "6.1"

# Process management
nix = "0.27"

# Networking
hyper = { version = "1.0", features = ["full"] }
hyper-util = { version = "0.1", features = ["full"] }
tokio-util = { version = "0.7", features = ["codec"] }

# Serialization
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# Error handling
anyhow = "1.0"
thiserror = "1.0"

# Logging
tracing = "0.1"
tracing-subscriber = "0.3"

# Utilities
uuid = { version = "1.0", features = ["v4"] }
chrono = { version = "0.4", features = ["serde"] }
futures = "0.3"
pin-project = "1.1"

# Virtual file system
tempfile = "3.8"

# WebAssembly specific
console_error_panic_hook = "0.1"
tracing-wasm = "0.2"

# Terminal emulation
termion = "2.0"
crossterm = "0.27"

[dev-dependencies]
wasm-bindgen-test = "0.3"
```

### Create Build Script

Create `build.sh`:

```bash
#!/bin/bash

# Build script for Rust WebContainer to WebAssembly

set -e

echo "🚀 Building Rust WebContainer to WebAssembly..."

# Check if wasm-pack is installed
if ! command -v wasm-pack &> /dev/null; then
    echo "❌ wasm-pack is not installed. Installing..."
    cargo install wasm-pack
fi

# Check if target is installed
if ! rustup target list | grep -q "wasm32-unknown-unknown (installed)"; then
    echo "📦 Installing wasm32-unknown-unknown target..."
    rustup target add wasm32-unknown-unknown
fi

# Clean previous builds
echo "🧹 Cleaning previous builds..."
cargo clean

# Build for WebAssembly
echo "🔨 Building for WebAssembly..."
wasm-pack build --target web --out-dir ../pkg

# Optimize the build
echo "⚡ Optimizing build..."
wasm-pack build --target web --out-dir ../pkg --release

echo "✅ Build complete! Output is in ../pkg/"
echo "📁 Files generated:"
ls -la ../pkg/

echo ""
echo "🎯 Next steps:"
echo "1. Copy the generated files to your project"
echo "2. Import the WebAssembly module in your JavaScript code"
echo "3. Replace @webcontainer/api imports with your custom implementation"
```

Make it executable:

```bash
chmod +x build.sh
```

## Step 2: Core Types and Error Handling {#step2}

Create `src/types.rs` to define all the data structures and error types:

```rust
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

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
```

## Step 3: Virtual File System Implementation {#step3}

Create `src/fs.rs` to implement the virtual file system:

```rust
use crate::types::{FileSystemEntry, WebContainerError};
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wasm_bindgen::prelude::*;

#[derive(Clone)]
pub struct VirtualFileSystem {
    inner: Arc<Mutex<InMemoryFileSystem>>,
    workdir: PathBuf,
}

#[derive(Clone)]
struct InMemoryFileSystem {
    files: HashMap<PathBuf, Vec<u8>>,
    directories: HashMap<PathBuf, bool>,
}

impl InMemoryFileSystem {
    fn new() -> Self {
        let mut fs = Self {
            files: HashMap::new(),
            directories: HashMap::new(),
        };
        // Create root directory
        fs.directories.insert(PathBuf::from("/"), true);
        fs
    }

    fn create_dir_all(&mut self, path: &Path) -> Result<(), std::io::Error> {
        let mut current = PathBuf::from("/");
        for component in path.components() {
            current = current.join(component);
            self.directories.insert(current.clone(), true);
        }
        Ok(())
    }

    fn create_dir(&mut self, path: &Path) -> Result<(), std::io::Error> {
        if self.directories.contains_key(path) {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "Directory already exists"));
        }
        self.directories.insert(path.to_path_buf(), true);
        Ok(())
    }

    fn read_file(&self, path: &Path) -> Result<Vec<u8>, std::io::Error> {
        self.files.get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "File not found"))
    }

    fn write_file(&mut self, path: &Path, content: &[u8]) -> Result<(), std::io::Error> {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            self.create_dir_all(parent)?;
        }
        self.files.insert(path.to_path_buf(), content.to_vec());
        Ok(())
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, std::io::Error> {
        if !self.directories.contains_key(path) {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Directory not found"));
        }

        let mut entries = Vec::new();

        // Add directories
        for (dir_path, _) in &self.directories {
            if dir_path.parent() == Some(path) && dir_path != path {
                entries.push(DirEntry {
                    path: dir_path.clone(),
                    is_file: false,
                });
            }
        }

        // Add files
        for (file_path, _) in &self.files {
            if file_path.parent() == Some(path) {
                entries.push(DirEntry {
                    path: file_path.clone(),
                    is_file: true,
                });
            }
        }

        Ok(entries)
    }

    fn metadata(&self, path: &Path) -> Result<Metadata, std::io::Error> {
        if self.files.contains_key(path) {
            Ok(Metadata {
                is_file: true,
                is_dir: false,
                size: Some(self.files[path].len() as u64),
            })
        } else if self.directories.contains_key(path) {
            Ok(Metadata {
                is_file: false,
                is_dir: true,
                size: None,
            })
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Path not found"))
        }
    }

    fn remove_file(&mut self, path: &Path) -> Result<(), std::io::Error> {
        self.files.remove(path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "File not found"))?;
        Ok(())
    }

    fn remove_dir(&mut self, path: &Path) -> Result<(), std::io::Error> {
        // Check if directory is empty
        let entries = self.read_dir(path)?;
        if !entries.is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::DirectoryNotEmpty, "Directory not empty"));
        }

        self.directories.remove(path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "Directory not found"))?;
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path) || self.directories.contains_key(path)
    }
}

#[derive(Debug)]
struct DirEntry {
    path: PathBuf,
    is_file: bool,
}

#[derive(Debug)]
struct Metadata {
    is_file: bool,
    is_dir: bool,
    size: Option<u64>,
}

impl VirtualFileSystem {
    pub fn new(workdir: &str) -> Self {
        let mut fs = InMemoryFileSystem::new();
        let workdir_path = PathBuf::from(workdir);
        fs.create_dir_all(&workdir_path).unwrap();

        Self {
            inner: Arc::new(Mutex::new(fs)),
            workdir: workdir_path,
        }
    }

    pub fn write_file(&self, path: &str, content: &[u8]) -> Result<(), WebContainerError> {
        let path = self.resolve_path(path)?;
        let mut fs = self.inner.lock().unwrap();
        fs.write_file(&path, content)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, WebContainerError> {
        let path = self.resolve_path(path)?;
        let fs = self.inner.lock().unwrap();
        fs.read_file(&path)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))
    }

    pub fn mkdir(&self, path: &str, recursive: bool) -> Result<(), WebContainerError> {
        let path = self.resolve_path(path)?;
        let mut fs = self.inner.lock().unwrap();

        if recursive {
            fs.create_dir_all(&path)
        } else {
            fs.create_dir(&path)
        }
        .map_err(|e| WebContainerError::FileSystemError(e.to_string()))
    }

    pub fn readdir(&self, path: &str) -> Result<Vec<FileSystemEntry>, WebContainerError> {
        let path = self.resolve_path(path)?;
        let fs = self.inner.lock().unwrap();
        let entries = fs.read_dir(&path)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))?;

        Ok(entries.into_iter().map(|entry| FileSystemEntry {
            name: entry.path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            path: entry.path.to_string_lossy().to_string(),
            is_file: entry.is_file,
            is_directory: !entry.is_file,
            size: None, // TODO: Implement size calculation
            modified: None, // TODO: Implement modification time
        }).collect())
    }

    pub fn exists(&self, path: &str) -> Result<bool, WebContainerError> {
        let path = self.resolve_path(path)?;
        let fs = self.inner.lock().unwrap();
        Ok(fs.exists(&path))
    }

    pub fn remove_file(&self, path: &str) -> Result<(), WebContainerError> {
        let path = self.resolve_path(path)?;
        let mut fs = self.inner.lock().unwrap();
        fs.remove_file(&path)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))
    }

    pub fn remove_dir(&self, path: &str) -> Result<(), WebContainerError> {
        let path = self.resolve_path(path)?;
        let mut fs = self.inner.lock().unwrap();
        fs.remove_dir(&path)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))
    }

    fn resolve_path(&self, path: &str) -> Result<PathBuf, WebContainerError> {
        let path = if path.starts_with('/') {
            PathBuf::from(path)
        } else {
            self.workdir.join(path)
        };

        // Validate path
        if path.to_string_lossy().contains("..") {
            return Err(WebContainerError::InvalidPath("Path traversal not allowed".to_string()));
        }

        Ok(path)
    }
}

// WebAssembly bindings
#[wasm_bindgen]
pub struct FileSystem {
    inner: VirtualFileSystem,
}

#[wasm_bindgen]
impl FileSystem {
    #[wasm_bindgen(constructor)]
    pub fn new(workdir: &str) -> Self {
        Self {
            inner: VirtualFileSystem::new(workdir),
        }
    }

    #[wasm_bindgen]
    pub fn write_file(&self, path: &str, content: &[u8]) -> Result<(), JsValue> {
        self.inner.write_file(path, content).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, JsValue> {
        self.inner.read_file(path).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn mkdir(&self, path: &str, recursive: bool) -> Result<(), JsValue> {
        self.inner.mkdir(path, recursive).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn readdir(&self, path: &str) -> Result<js_sys::Array, JsValue> {
        let entries = self.inner.readdir(path).map_err(|e| e.into())?;
        let array = js_sys::Array::new();

        for entry in entries {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"name".into(), &entry.name.into()).unwrap();
            js_sys::Reflect::set(&obj, &"path".into(), &entry.path.into()).unwrap();
            js_sys::Reflect::set(&obj, &"isFile".into(), &entry.is_file.into()).unwrap();
            js_sys::Reflect::set(&obj, &"isDirectory".into(), &entry.is_directory.into()).unwrap();
            array.push(&obj);
        }

        Ok(array)
    }

    #[wasm_bindgen]
    pub fn exists(&self, path: &str) -> Result<bool, JsValue> {
        self.inner.exists(path).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn remove_file(&self, path: &str) -> Result<(), JsValue> {
        self.inner.remove_file(path).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn remove_dir(&self, path: &str) -> Result<(), JsValue> {
        self.inner.remove_dir(path).map_err(|e| e.into())
    }
}
```

This is the first part of the tutorial. The virtual file system provides:

- In-memory file storage
- Directory creation and traversal
- File read/write operations
- Path resolution and validation
- WebAssembly bindings for JavaScript integration

## Next Steps

Continue with the remaining steps:

- Step 4: Process Management
- Step 5: File Watching System
- Step 6: Port Monitoring
- Step 7: Main WebContainer Integration
- Step 8: JavaScript Bindings
- Step 9: Building and Testing
- Step 10: Integration with Web Applications

Each step builds upon the previous ones, creating a complete WebContainer implementation.
