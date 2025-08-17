use crate::fs::VirtualFileSystem;
use crate::types::{WatchEvent, WatchEventType, WatchOptions, WebContainerError};
use futures::channel::mpsc;
use futures::StreamExt;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use wasm_bindgen::prelude::*;

pub struct FileWatcher {
    fs: VirtualFileSystem,
    watcher: Option<RecommendedWatcher>,
    event_sender: broadcast::Sender<WatchEvent>,
    watched_paths: Arc<Mutex<HashMap<PathBuf, WatchOptions>>>,
}

impl FileWatcher {
    pub fn new(fs: VirtualFileSystem) -> Self {
        let (event_sender, _) = broadcast::channel(100);
        
        Self {
            fs,
            watcher: None,
            event_sender,
            watched_paths: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn watch_paths(&mut self, options: WatchOptions) -> Result<(), WebContainerError> {
        // Create a temporary directory for watching
        let _temp_dir = tempfile::tempdir()
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))?;

        // Set up the watcher
        let (mut tx, mut rx) = mpsc::channel(100);
        let mut watcher = RecommendedWatcher::new(
            move |res: Result<Event, _>| {
                let _ = tx.try_send(res);
            },
            Config::default(),
        ).map_err(|e| WebContainerError::FileSystemError(e.to_string()))?;

        // Watch the working directory
        let workdir = self.fs.workdir();
        watcher.watch(workdir, RecursiveMode::Recursive)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))?;

        // Store the watcher
        self.watcher = Some(watcher);

        // Store the watch options
        {
            let mut watched_paths = self.watched_paths.lock().unwrap();
            watched_paths.insert(workdir.to_path_buf(), options);
        }

        // Spawn a task to handle events
        let event_sender = self.event_sender.clone();
        let watched_paths = self.watched_paths.clone();
        let fs = self.fs.clone();

        wasm_bindgen_futures::spawn_local(async move {
            while let Some(res) = rx.next().await {
                match res {
                    Ok(event) => {
                        if let Err(e) = Self::process_event(&event, &event_sender, &watched_paths, &fs).await {
                            eprintln!("Error processing watch event: {}", e);
                        }
                    }
                    Err(e) => {
                        eprintln!("Watch error: {}", e);
                    }
                }
            }
        });

        Ok(())
    }

    async fn process_event(
        event: &Event,
        event_sender: &broadcast::Sender<WatchEvent>,
        watched_paths: &Arc<Mutex<HashMap<PathBuf, WatchOptions>>>,
        fs: &VirtualFileSystem,
    ) -> Result<(), WebContainerError> {
        for path in &event.paths {
            // Check if this path should be watched based on include/exclude patterns
            let watched_paths = watched_paths.lock().unwrap();
            for (watched_path, options) in watched_paths.iter() {
                if path.starts_with(watched_path) {
                    // Check include patterns
                    let matches_include = options.include.is_empty() || 
                        options.include.iter().any(|pattern| Self::matches_pattern(path, pattern));
                    
                    // Check exclude patterns
                    let matches_exclude = options.exclude.iter().any(|pattern| Self::matches_pattern(path, pattern));
                    
                    if matches_include && !matches_exclude {
                        let options_clone = options.clone();
                        drop(watched_paths); // Drop the mutex guard before the await
                        return Self::create_and_send_event(event, path, &options_clone, event_sender, fs).await;
                    }
                }
            }
        }

        Ok(())
    }

    async fn create_and_send_event(
        event: &Event,
        path: &Path,
        options: &WatchOptions,
        event_sender: &broadcast::Sender<WatchEvent>,
        fs: &VirtualFileSystem,
    ) -> Result<(), WebContainerError> {
        let event_type = match event.kind {
            EventKind::Create(_) => {
                if path.is_file() {
                    WatchEventType::AddFile
                } else {
                    WatchEventType::AddDir
                }
            }
            EventKind::Modify(_) => WatchEventType::Change,
            EventKind::Remove(_) => {
                if path.is_file() {
                    WatchEventType::RemoveFile
                } else {
                    WatchEventType::RemoveDir
                }
            }
            _ => return Ok(()), // Ignore other event types
        };

        let relative_path = path.strip_prefix(fs.workdir())
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();

        let buffer = if options.include_content && event_type == WatchEventType::AddFile || event_type == WatchEventType::Change {
            match fs.read_file(&relative_path).await {
                Ok(content) => Some(content),
                Err(_) => None,
            }
        } else {
            None
        };

        let watch_event = WatchEvent {
            event_type,
            path: relative_path,
            buffer,
        };

        let _ = event_sender.send(watch_event);
        Ok(())
    }

    fn matches_pattern(path: &Path, pattern: &str) -> bool {
        // Simple pattern matching - in a real implementation, you'd use a proper glob library
        let path_str = path.to_string_lossy();
        
        if pattern.contains('*') {
            // Convert glob pattern to regex-like matching
            let pattern = pattern.replace("*", ".*");
            // This is a simplified implementation
            path_str.contains(&pattern.replace(".*", ""))
        } else {
            path_str.contains(pattern)
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<WatchEvent> {
        self.event_sender.subscribe()
    }
}

// JavaScript bindings for file watching
#[wasm_bindgen]
pub struct FileWatcherJS {
    inner: FileWatcher,
    event_target: web_sys::EventTarget,
}

#[wasm_bindgen]
impl FileWatcherJS {
    #[wasm_bindgen(constructor)]
    pub fn new(fs: &crate::fs::FileSystem) -> Self {
        let inner = FileWatcher::new(fs.get_inner());
        let event_target = web_sys::EventTarget::new().unwrap();
        
        Self {
            inner,
            event_target,
        }
    }

    #[wasm_bindgen]
    pub async fn watch_paths(&mut self, options: js_sys::Object) -> Result<(), JsValue> {
        let include = if let Ok(include_array) = js_sys::Reflect::get(&options, &"include".into()) {
            if include_array.is_array() {
                let array = js_sys::Array::from(&include_array);
                array.iter().map(|v| v.as_string().unwrap_or_default()).collect()
            } else {
                vec![]
            }
        } else {
            vec![]
        };

        let exclude = if let Ok(exclude_array) = js_sys::Reflect::get(&options, &"exclude".into()) {
            if exclude_array.is_array() {
                let array = js_sys::Array::from(&exclude_array);
                array.iter().map(|v| v.as_string().unwrap_or_default()).collect()
            } else {
                vec![]
            }
        } else {
            vec![]
        };

        let include_content = js_sys::Reflect::get(&options, &"includeContent".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let watch_options = WatchOptions {
            include,
            exclude,
            include_content,
        };

        self.inner.watch_paths(watch_options).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub fn add_event_listener(&self, _event_type: &str, callback: js_sys::Function) {
        let _event_target = self.event_target.clone();
        let callback = callback.clone();
        
        // Spawn a task to listen for events and call the JavaScript callback
        let mut receiver = self.inner.subscribe();
        wasm_bindgen_futures::spawn_local(async move {
            while let Ok(event) = receiver.recv().await {
                let event_obj = js_sys::Object::new();
                
                // Set event properties
                js_sys::Reflect::set(&event_obj, &"type".into(), &format!("{:?}", event.event_type).into()).unwrap();
                js_sys::Reflect::set(&event_obj, &"path".into(), &event.path.into()).unwrap();
                
                if let Some(buffer) = event.buffer {
                    let array = js_sys::Uint8Array::new_with_length(buffer.len() as u32);
                    array.copy_from(&buffer);
                    js_sys::Reflect::set(&event_obj, &"buffer".into(), &array).unwrap();
                }
                
                // Call the JavaScript callback
                let _ = callback.call1(&JsValue::undefined(), &event_obj);
            }
        });
    }
}
