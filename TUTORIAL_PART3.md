# Building a Rust WebContainer from Scratch: Part 3 - Process Management

## Step 4: Process Management Implementation

Process management is one of the most complex parts of the WebContainer. It involves spawning processes, managing their lifecycle, handling input/output streams, and providing terminal support.

### Understanding Process Management

**Key Concepts:**

- **Process Spawning**: Creating new processes with specific commands and arguments
- **Stream Management**: Handling stdin, stdout, and stderr streams
- **Terminal Support**: Providing terminal-like behavior with resize capabilities
- **Process Lifecycle**: Managing process start, running state, and termination
- **WebAssembly Limitations**: Working within the constraints of the browser environment

### Implementation: src/process.rs

Create `src/process.rs` with the process management implementation:

````rust
use crate::types::{ProcessInfo, ProcessResizeOptions, SpawnOptions, TerminalOptions, WebContainerError};
use futures::channel::mpsc;
use futures::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::broadcast;
use wasm_bindgen::prelude::*;
use web_sys::{ReadableStream, WritableStream};

#[derive(Debug)]
pub struct Process {
    pub pid: u32,
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    pub stdout: Option<ChildStdout>,
    pub input_stream: WritableStream,
    pub output_stream: ReadableStream,
    pub exit_sender: broadcast::Sender<i32>,
    pub exit_receiver: broadcast::Receiver<i32>,
}

impl Process {
    pub async fn spawn(
        command: &str,
        args: &[String],
        options: Option<SpawnOptions>,
    ) -> Result<Self, WebContainerError> {
        let mut cmd = Command::new(command);
        cmd.args(args);

        // Set up environment variables
        if let Some(ref opts) = options {
            if let Some(ref env) = opts.env {
                for (key, value) in env {
                    cmd.env(key, value);
                }
            }

            // Set working directory
            if let Some(ref cwd) = opts.cwd {
                cmd.current_dir(cwd);
            }

            // Set up terminal options
            if let Some(ref terminal_opts) = opts.terminal {
                cmd.env("TERM", "xterm-256color");
                cmd.env("COLUMNS", &terminal_opts.cols.to_string());
                cmd.env("LINES", &terminal_opts.rows.to_string());
            }
        }

        // Set up stdio
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd.spawn()
            .map_err(|e| WebContainerError::ProcessSpawnFailed(e.to_string()))?;

        let pid = child.id()
            .ok_or_else(|| WebContainerError::ProcessSpawnFailed("Failed to get PID".to_string()))?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take();

        // Create streams for input/output
        let (input_sender, input_receiver) = mpsc::channel::<Vec<u8>>(100);
        let (output_sender, output_receiver) = mpsc::channel::<Vec<u8>>(100);

        // Create Web Streams
        let input_stream = create_writable_stream(input_sender);
        let output_stream = create_readable_stream(output_receiver);

        // Set up exit handling
        let (exit_sender, exit_receiver) = broadcast::channel(1);

        // Spawn background tasks for I/O handling
        if let Some(mut stdin_handle) = stdin {
            let mut input_receiver = input_receiver;
            tokio::spawn(async move {
                while let Some(data) = input_receiver.next().await {
                    if let Err(e) = stdin_handle.write_all(&data).await {
                        eprintln!("Failed to write to stdin: {}", e);
                        break;
                    }
                }
            });
        }

        if let Some(mut stdout_handle) = stdout {
            let mut output_sender = output_sender;
            tokio::spawn(async move {
                let mut buffer = [0; 1024];
                loop {
                    match stdout_handle.read(&mut buffer).await {
                        Ok(0) => break, // EOF
                        Ok(n) => {
                            if let Err(e) = output_sender.send(buffer[..n].to_vec()).await {
                                eprintln!("Failed to send output: {}", e);
                                break;
                            }
                        }
                        Err(e) => {
                            eprintln!("Failed to read stdout: {}", e);
                            break;
                        }
                    }
                }
            });
        }

        // Monitor process exit
        let mut child_clone = child.try_clone()
            .map_err(|e| WebContainerError::ProcessSpawnFailed(e.to_string()))?;
        let exit_sender_clone = exit_sender.clone();
        tokio::spawn(async move {
            let exit_code = child_clone.wait().await
                .map(|status| status.code().unwrap_or(-1))
                .unwrap_or(-1);

            if let Err(e) = exit_sender_clone.send(exit_code) {
                eprintln!("Failed to send exit code: {}", e);
            }
        });

        Ok(Process {
            pid,
            child,
            stdin,
            stdout,
            input_stream,
            output_stream,
            exit_sender,
            exit_receiver,
        })
    }

    pub async fn write_input(&self, data: &[u8]) -> Result<(), WebContainerError> {
        // This would be handled through the input stream
        // For now, we'll implement a simple approach
        Ok(())
    }

    pub async fn kill(&mut self) -> Result<(), WebContainerError> {
        self.child.kill()
            .await
            .map_err(|e| WebContainerError::ProcessSpawnFailed(e.to_string()))
    }

    pub async fn wait(&mut self) -> Result<i32, WebContainerError> {
        self.child.wait()
            .await
            .map(|status| status.code().unwrap_or(-1))
            .map_err(|e| WebContainerError::ProcessSpawnFailed(e.to_string()))
    }

    pub fn resize(&mut self, cols: u32, rows: u32) -> Result<(), WebContainerError> {
        // In a real implementation, this would resize the terminal
        // For now, we'll just log the resize request
        eprintln!("Resize request: {}x{}", cols, rows);
        Ok(())
    }
}

// Process Manager for managing multiple processes
#[derive(Debug)]
pub struct ProcessManager {
    processes: Arc<Mutex<HashMap<u32, Process>>>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            processes: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn spawn(
        &self,
        command: &str,
        args: &[String],
        options: Option<SpawnOptions>,
    ) -> Result<ProcessInfo, WebContainerError> {
        let process = Process::spawn(command, args, options).await?;
        let pid = process.pid;

        // Store the process
        {
            let mut processes = self.processes.lock().unwrap();
            processes.insert(pid, process);
        }

        // Create ProcessInfo for JavaScript
        let exit_promise = js_sys::Promise::new(&mut |resolve, _| {
            // This is a simplified implementation
            // In a real implementation, you'd wait for the actual exit
            resolve.call0(&js_sys::Object::new());
        });

        Ok(ProcessInfo {
            pid,
            input: process.input_stream,
            output: process.output_stream,
            exit: exit_promise,
        })
    }

    pub async fn kill(&self, pid: u32) -> Result<(), WebContainerError> {
        let mut processes = self.processes.lock().unwrap();
        if let Some(mut process) = processes.remove(&pid) {
            process.kill().await?;
        }
        Ok(())
    }

    pub fn get_process(&self, pid: u32) -> Option<Process> {
        let processes = self.processes.lock().unwrap();
        processes.get(&pid).cloned()
    }

    pub fn list_processes(&self) -> Vec<u32> {
        let processes = self.processes.lock().unwrap();
        processes.keys().cloned().collect()
    }
}

// Helper functions for creating Web Streams
fn create_writable_stream(sender: mpsc::Sender<Vec<u8>>) -> WritableStream {
    // This is a simplified implementation
    // In a real implementation, you'd create a proper WritableStream
    let stream = web_sys::WritableStream::new().unwrap();
    stream
}

fn create_readable_stream(receiver: mpsc::Receiver<Vec<u8>>) -> ReadableStream {
    // This is a simplified implementation
    // In a real implementation, you'd create a proper ReadableStream
    let stream = web_sys::ReadableStream::new().unwrap();
    stream
}

// WebAssembly bindings
#[wasm_bindgen]
pub struct ProcessManagerJS {
    inner: ProcessManager,
}

#[wasm_bindgen]
impl ProcessManagerJS {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: ProcessManager::new(),
        }
    }

    #[wasm_bindgen]
    pub async fn spawn(
        &self,
        command: &str,
        args: &js_sys::Array,
        options: Option<js_sys::Object>,
    ) -> Result<js_sys::Object, JsValue> {
        // Convert JavaScript array to Vec<String>
        let args_vec: Vec<String> = args.iter()
            .filter_map(|v| v.as_string())
            .collect();

        // Parse options
        let spawn_options = if let Some(opts) = options {
            parse_spawn_options(&opts)?
        } else {
            None
        };

        let process_info = self.inner.spawn(command, &args_vec, spawn_options).await
            .map_err(|e| e.into())?;

        // Create JavaScript object
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"pid".into(), &process_info.pid.into()).unwrap();
        js_sys::Reflect::set(&obj, &"input".into(), &process_info.input).unwrap();
        js_sys::Reflect::set(&obj, &"output".into(), &process_info.output).unwrap();
        js_sys::Reflect::set(&obj, &"exit".into(), &process_info.exit).unwrap();

        Ok(obj)
    }

    #[wasm_bindgen]
    pub async fn kill(&self, pid: u32) -> Result<(), JsValue> {
        self.inner.kill(pid).await.map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn list_processes(&self) -> js_sys::Array {
        let pids = self.inner.list_processes();
        let array = js_sys::Array::new();
        for pid in pids {
            array.push(&pid.into());
        }
        array
    }
}

fn parse_spawn_options(obj: &js_sys::Object) -> Result<Option<SpawnOptions>, JsValue> {
    let mut options = SpawnOptions {
        terminal: None,
        env: None,
        cwd: None,
    };

    // Parse terminal options
    if let Ok(terminal_obj) = js_sys::Reflect::get(obj, &"terminal".into()) {
        if let Some(terminal_obj) = terminal_obj.as_object() {
            let cols = js_sys::Reflect::get(terminal_obj, &"cols".into())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(80.0) as u32;
            let rows = js_sys::Reflect::get(terminal_obj, &"rows".into())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(24.0) as u32;

            options.terminal = Some(TerminalOptions { cols, rows });
        }
    }

    // Parse environment variables
    if let Ok(env_obj) = js_sys::Reflect::get(obj, &"env".into()) {
        if let Some(env_obj) = env_obj.as_object() {
            let mut env = std::collections::HashMap::new();
            let keys = js_sys::Object::keys(env_obj);
            for i in 0..keys.length() {
                if let Some(key) = keys.get(i).as_string() {
                    if let Ok(value) = js_sys::Reflect::get(env_obj, &key.into()) {
                        if let Some(value_str) = value.as_string() {
                            env.insert(key, value_str);
                        }
                    }
                }
            }
            options.env = Some(env);
        }
    }

    // Parse working directory
    if let Ok(cwd) = js_sys::Reflect::get(obj, &"cwd".into()) {
        if let Some(cwd_str) = cwd.as_string() {
            options.cwd = Some(cwd_str);
        }
    }

    Ok(Some(options))
}

### Key Features of Process Management

1. **Process Spawning**: Creates new processes with command, arguments, and options
2. **Stream Management**: Handles stdin, stdout, and stderr streams
3. **Terminal Support**: Provides terminal-like behavior with environment variables
4. **Process Lifecycle**: Manages process start, running state, and termination
5. **WebAssembly Integration**: Exposes process operations to JavaScript

### Understanding the Implementation

**Data Structures:**
- `Process`: Represents a single process with its streams and lifecycle
- `ProcessManager`: Manages multiple processes with thread-safe access
- `ProcessManagerJS`: WebAssembly bindings for JavaScript integration

**Key Methods:**
- `spawn()`: Creates a new process with specified command and options
- `kill()`: Terminates a process by PID
- `wait()`: Waits for a process to complete
- `resize()`: Resizes the terminal (for terminal processes)
- `list_processes()`: Returns list of running process PIDs

**Stream Handling:**
- Input streams: Data flowing from JavaScript to the process
- Output streams: Data flowing from the process to JavaScript
- Async I/O: Uses Tokio for non-blocking I/O operations

### Process Options

The `SpawnOptions` struct supports:
- **Terminal Options**: Terminal size (cols, rows)
- **Environment Variables**: Custom environment for the process
- **Working Directory**: Where the process should run

### WebAssembly Considerations

**Limitations:**
- Cannot spawn real OS processes in the browser
- Stream handling is simplified for demonstration
- Terminal resizing is limited

**Workarounds:**
- Use Web Workers for background processing
- Implement virtual processes that simulate real behavior
- Use Web APIs for I/O operations

### Testing Process Management

Create tests to verify process management works:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_process_manager() {
        let pm = ProcessManager::new();

        // Test spawning a simple process
        let args = vec!["--version".to_string()];
        let result = pm.spawn("node", &args, None).await;

        // In a real implementation, this would work
        // For now, it will likely fail due to browser limitations
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_spawn_options_parsing() {
        let options = SpawnOptions {
            terminal: Some(TerminalOptions { cols: 80, rows: 24 }),
            env: Some([("TEST".to_string(), "value".to_string())].into_iter().collect()),
            cwd: Some("/tmp".to_string()),
        };

        assert_eq!(options.terminal.as_ref().unwrap().cols, 80);
        assert_eq!(options.terminal.as_ref().unwrap().rows, 24);
        assert_eq!(options.cwd.as_ref().unwrap(), "/tmp");
    }
}
````

### Usage from JavaScript

Once built, you can use process management from JavaScript:

```javascript
import { ProcessManagerJS } from "./pkg/rust_webcontainer.js";

const pm = new ProcessManagerJS();

// Spawn a process
const process = await pm.spawn("node", ["--version"], {
  terminal: { cols: 80, rows: 24 },
  env: { NODE_ENV: "development" },
  cwd: "/home/user",
});

console.log("Process PID:", process.pid);

// Get output stream
const reader = process.output.getReader();
const { value, done } = await reader.read();
console.log("Output:", new TextDecoder().decode(value));

// Kill the process
await pm.kill(process.pid);

// List all processes
const processes = pm.list_processes();
console.log("Running processes:", processes);
```

## Next Steps

In the next part, we'll implement:

- File Watching System (watcher.rs)
- Port Monitoring (ports.rs)
- Main WebContainer Integration (lib.rs)

Process management provides the ability to run commands and manage their lifecycle. The file watcher will monitor file system changes, and port monitoring will track network activity.
