# Building a Rust WebContainer from Scratch: Part 1 - Introduction and Setup

## Introduction to WebAssembly and WASI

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

## Project Overview

Our Rust WebContainer will provide:

1. **Virtual File System**: Complete file system emulation
2. **Process Management**: Spawn and control processes
3. **File Watching**: Real-time file system monitoring
4. **Port Monitoring**: Network port tracking
5. **Event System**: Comprehensive event handling
6. **JavaScript API**: Easy integration with web applications

## Setting Up the Development Environment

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

## Step 1: Project Structure and Dependencies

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

## Step 2: Core Types and Error Handling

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

## Next Steps

In the next part, we'll implement:

- Virtual File System (fs.rs)
- Process Management (process.rs)
- File Watching System (watcher.rs)
- Port Monitoring (ports.rs)
- Main WebContainer Integration (lib.rs)

This foundation provides the core types and error handling that all other components will use.
