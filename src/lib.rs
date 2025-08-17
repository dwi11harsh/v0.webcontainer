mod fs;
mod ports;
mod process;
mod types;
mod watcher;

use crate::fs::{FileSystem, VirtualFileSystem};
use crate::ports::PortMonitorJS;
use crate::process::ProcessManagerJS;
use crate::types::{WebContainerConfig, WebContainerError};
use crate::watcher::FileWatcherJS;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen]
pub struct WebContainer {
    fs: FileSystem,
    process_manager: ProcessManagerJS,
    port_monitor: PortMonitorJS,
    file_watcher: FileWatcherJS,
    workdir: String,
}

#[wasm_bindgen]
impl WebContainer {
    #[wasm_bindgen(constructor)]
    pub fn new(config: js_sys::Object) -> Result<WebContainer, JsValue> {
        // Parse config
        let workdir_name = js_sys::Reflect::get(&config, &"workdirName".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "project".to_string());

        let fs = FileSystem::new(&workdir_name);
        let process_manager = ProcessManagerJS::new();
        let port_monitor = PortMonitorJS::new();
        let file_watcher = FileWatcherJS::new(&fs);

        Ok(WebContainer {
            fs,
            process_manager,
            port_monitor,
            file_watcher,
            workdir: format!("/home/{}", workdir_name),
        })
    }

    #[wasm_bindgen]
    pub async fn boot(config: js_sys::Object) -> Result<WebContainer, JsValue> {
        // Start port monitoring
        let mut port_monitor = PortMonitorJS::new();
        port_monitor.start_monitoring()?;

        let webcontainer = WebContainer::new(config)?;
        
        // Start port monitoring in the webcontainer
        webcontainer.port_monitor.start_monitoring()?;

        Ok(webcontainer)
    }

    #[wasm_bindgen]
    pub fn get_workdir(&self) -> String {
        self.workdir.clone()
    }

    #[wasm_bindgen]
    pub fn get_fs(&self) -> FileSystem {
        self.fs.clone()
    }

    #[wasm_bindgen]
    pub async fn spawn(
        &self,
        command: &str,
        args: &js_sys::Array,
        options: Option<js_sys::Object>,
    ) -> Result<js_sys::Object, JsValue> {
        self.process_manager.spawn(command, args, options).await
    }

    #[wasm_bindgen]
    pub fn on(&self, event_type: &str, callback: js_sys::Function) {
        match event_type {
            "port" => {
                self.port_monitor.on(event_type, callback);
            }
            _ => {
                // Handle other event types
                eprintln!("Unsupported event type: {}", event_type);
            }
        }
    }

    #[wasm_bindgen]
    pub fn internal(&self) -> js_sys::Object {
        let obj = js_sys::Object::new();
        
        // Add watchPaths method
        let watch_paths_fn = js_sys::Function::new_no_args(&mut |args| {
            // This would need to be properly implemented with async handling
            // For now, we'll just return a no-op function
        });
        
        js_sys::Reflect::set(&obj, &"watchPaths".into(), &watch_paths_fn).unwrap();
        
        obj
    }
}

// Helper function to create a WebContainer instance from JavaScript
#[wasm_bindgen]
pub fn create_webcontainer(config: js_sys::Object) -> Result<WebContainer, JsValue> {
    WebContainer::new(config)
}

// Initialize the WebAssembly module
#[wasm_bindgen(start)]
pub fn start() {
    // Set up console logging for debugging
    console_error_panic_hook::set_once();
    
    // Initialize tracing
    tracing_wasm::set_as_global_default();
}

// Export the types for JavaScript
#[wasm_bindgen]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

// Re-export the file system for direct access
#[wasm_bindgen]
pub fn create_filesystem(workdir_name: &str) -> FileSystem {
    FileSystem::new(workdir_name)
}

// Re-export the process manager for direct access
#[wasm_bindgen]
pub fn create_process_manager() -> ProcessManagerJS {
    ProcessManagerJS::new()
}

// Re-export the port monitor for direct access
#[wasm_bindgen]
pub fn create_port_monitor() -> PortMonitorJS {
    PortMonitorJS::new()
}

// Re-export the file watcher for direct access
#[wasm_bindgen]
pub fn create_file_watcher(fs: &FileSystem) -> FileWatcherJS {
    FileWatcherJS::new(fs)
}
