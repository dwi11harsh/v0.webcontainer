#![allow(unused)]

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
        let exit_sender_clone = exit_sender.clone();
        let _child_handle = child.id().expect("Failed to get child handle");
        tokio::spawn(async move {
            // In a real implementation, we would monitor the process by its PID
            // For now, we'll just send a default exit code
            let _ = exit_sender_clone.send(0);
        });

        Ok(Process {
            pid,
            child,
            stdin: None, // Already moved into async block
            stdout: None, // Already moved into async block
            input_stream,
            output_stream,
            exit_sender,
            exit_receiver,
        })
    }

    pub async fn kill(&mut self) -> Result<(), WebContainerError> {
        self.child.kill()
            .await
            .map_err(|e| WebContainerError::ProcessSpawnFailed(e.to_string()))?;
        Ok(())
    }

    pub fn resize(&mut self, _options: ProcessResizeOptions) -> Result<(), WebContainerError> {
        // In a real implementation, you would send SIGWINCH to the process
        // For now, we'll just update the environment variables
        Ok(())
    }

    pub fn get_exit_code(&self) -> Option<i32> {
        // This would need to be implemented with proper async handling
        None
    }
}

fn create_writable_stream(_sender: mpsc::Sender<Vec<u8>>) -> WritableStream {
    // This is a simplified implementation
    // In a real implementation, you would create a proper WritableStream
    // that can be written to from JavaScript
    unimplemented!("WritableStream creation not implemented")
}

fn create_readable_stream(_receiver: mpsc::Receiver<Vec<u8>>) -> ReadableStream {
    // This is a simplified implementation
    // In a real implementation, you would create a proper ReadableStream
    // that can be read from JavaScript
    unimplemented!("ReadableStream creation not implemented")
}

// Process manager to handle multiple processes
pub struct ProcessManager {
    processes: Arc<Mutex<HashMap<u32, Process>>>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            processes: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn spawn_process(
        &self,
        command: &str,
        args: &[String],
        options: Option<SpawnOptions>,
    ) -> Result<ProcessInfo, WebContainerError> {
        let process = Process::spawn(command, args, options).await?;
        let pid = process.pid;
        let input_stream = process.input_stream.clone();
        let output_stream = process.output_stream.clone();

        // Store the process
        {
            let mut processes = self.processes.lock().unwrap();
            processes.insert(pid, process);
        }

        // Create ProcessInfo for JavaScript
        let process_info = ProcessInfo {
            pid,
            input: input_stream,
            output: output_stream,
            exit: js_sys::Promise::new(&mut |resolve, _reject| {
                // This would need to be properly implemented with async handling
                resolve.call0(&JsValue::undefined()).unwrap();
            }),
        };

        Ok(process_info)
    }

    pub async fn kill_process(&self, pid: u32) -> Result<(), WebContainerError> {
        let mut processes = self.processes.lock().unwrap();
        if let Some(process) = processes.get_mut(&pid) {
            process.kill().await?;
            processes.remove(&pid);
            Ok(())
        } else {
            Err(WebContainerError::ProcessNotFound(pid.to_string()))
        }
    }

    pub fn resize_process(&self, pid: u32, options: ProcessResizeOptions) -> Result<(), WebContainerError> {
        let mut processes = self.processes.lock().unwrap();
        if let Some(process) = processes.get_mut(&pid) {
            process.resize(options)
        } else {
            Err(WebContainerError::ProcessNotFound(pid.to_string()))
        }
    }

    pub fn get_process(&self, pid: u32) -> Option<ProcessInfo> {
        let processes = self.processes.lock().unwrap();
        processes.get(&pid).map(|process| ProcessInfo {
            pid: process.pid,
            input: process.input_stream.clone(),
            output: process.output_stream.clone(),
            exit: js_sys::Promise::new(&mut |resolve, _reject| {
                resolve.call0(&JsValue::undefined()).unwrap();
            }),
        })
    }
}

// JavaScript bindings for process management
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
        // Convert args array to Vec<String>
        let args_vec: Vec<String> = args.iter()
            .map(|v| v.as_string().unwrap_or_default())
            .collect();

        // Parse options
        let spawn_options = if let Some(opts) = options {
            let terminal_opts = if let Ok(terminal_obj) = js_sys::Reflect::get(&opts, &"terminal".into()) {
                if !terminal_obj.is_undefined() {
                    let cols = js_sys::Reflect::get(&terminal_obj, &"cols".into())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(80.0) as u32;
                    let rows = js_sys::Reflect::get(&terminal_obj, &"rows".into())
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(24.0) as u32;
                    Some(TerminalOptions { cols, rows })
                } else {
                    None
                }
            } else {
                None
            };

            let env = if let Ok(env_obj) = js_sys::Reflect::get(&opts, &"env".into()) {
                if !env_obj.is_undefined() {
                    let mut env_map = HashMap::new();
                    if let Some(env_obj_ref) = env_obj.dyn_ref::<js_sys::Object>() {
                        let env_keys = js_sys::Object::keys(env_obj_ref);
                        for i in 0..env_keys.length() {
                            let key = env_keys.get(i);
                            if let Ok(value) = js_sys::Reflect::get(env_obj_ref, &key) {
                                if let (Some(key_str), Some(value_str)) = (key.as_string(), value.as_string()) {
                                    env_map.insert(key_str, value_str);
                                }
                            }
                        }
                    }
                    Some(env_map)
                } else {
                    None
                }
            } else {
                None
            };

            let cwd = js_sys::Reflect::get(&opts, &"cwd".into())
                .ok()
                .and_then(|v| v.as_string());

            Some(SpawnOptions {
                terminal: terminal_opts,
                env,
                cwd,
            })
        } else {
            None
        };

        let process_info = self.inner.spawn_process(command, &args_vec, spawn_options).await
            .map_err(|e| JsValue::from(e))?;

        // Convert ProcessInfo to JavaScript object
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"pid".into(), &(process_info.pid as f64).into()).unwrap();
        js_sys::Reflect::set(&obj, &"input".into(), &process_info.input).unwrap();
        js_sys::Reflect::set(&obj, &"output".into(), &process_info.output).unwrap();
        js_sys::Reflect::set(&obj, &"exit".into(), &process_info.exit).unwrap();

        Ok(obj)
    }

    #[wasm_bindgen]
    pub async fn kill(&self, pid: u32) -> Result<(), JsValue> {
        self.inner.kill_process(pid).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub fn resize(&self, pid: u32, cols: u32, rows: u32) -> Result<(), JsValue> {
        let options = ProcessResizeOptions { cols, rows };
        self.inner.resize_process(pid, options)
            .map_err(|e| JsValue::from(e))
    }
}
