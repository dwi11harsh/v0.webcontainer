use crate::types::{FileSystemEntry, WebContainerError};
use anyhow::Result;
use memfs::MemFS;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::fs;
use wasm_bindgen::prelude::*;

#[derive(Clone)]
pub struct VirtualFileSystem {
    inner: Arc<Mutex<MemFS>>,
    workdir: PathBuf,
}

impl VirtualFileSystem {
    pub fn new(workdir_name: &str) -> Self {
        let workdir = PathBuf::from("/home").join(workdir_name);
        let memfs = MemFS::new();
        
        // Create the working directory
        memfs.create_dir_all(&workdir).expect("Failed to create workdir");
        
        Self {
            inner: Arc::new(Mutex::new(memfs)),
            workdir,
        }
    }

    pub fn workdir(&self) -> &Path {
        &self.workdir
    }

    pub async fn read_file(&self, path: &str) -> Result<Vec<u8>, WebContainerError> {
        let fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        match fs.read_file(&full_path) {
            Ok(content) => Ok(content),
            Err(_) => Err(WebContainerError::FileNotFound(path.to_string())),
        }
    }

    pub async fn read_file_to_string(&self, path: &str) -> Result<String, WebContainerError> {
        let content = self.read_file(path).await?;
        String::from_utf8(content)
            .map_err(|_| WebContainerError::FileSystemError("Invalid UTF-8".to_string()))
    }

    pub async fn write_file(&self, path: &str, content: &[u8]) -> Result<(), WebContainerError> {
        let mut fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        // Ensure parent directory exists
        if let Some(parent) = full_path.parent() {
            fs.create_dir_all(parent)
                .map_err(|_| WebContainerError::FileSystemError("Failed to create parent directory".to_string()))?;
        }
        
        fs.write_file(&full_path, content)
            .map_err(|_| WebContainerError::FileSystemError("Failed to write file".to_string()))?;
        
        Ok(())
    }

    pub async fn write_file_string(&self, path: &str, content: &str) -> Result<(), WebContainerError> {
        self.write_file(path, content.as_bytes()).await
    }

    pub async fn mkdir(&self, path: &str, options: Option<MkdirOptions>) -> Result<(), WebContainerError> {
        let mut fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        let recursive = options.map(|opt| opt.recursive).unwrap_or(false);
        
        if recursive {
            fs.create_dir_all(&full_path)
                .map_err(|_| WebContainerError::FileSystemError("Failed to create directory".to_string()))?;
        } else {
            fs.create_dir(&full_path)
                .map_err(|_| WebContainerError::FileSystemError("Failed to create directory".to_string()))?;
        }
        
        Ok(())
    }

    pub async fn read_dir(&self, path: &str) -> Result<Vec<FileSystemEntry>, WebContainerError> {
        let fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        match fs.read_dir(&full_path) {
            Ok(entries) => {
                let mut result = Vec::new();
                for entry in entries {
                    let metadata = fs.metadata(&entry.path())
                        .map_err(|_| WebContainerError::FileSystemError("Failed to get metadata".to_string()))?;
                    
                    result.push(FileSystemEntry {
                        name: entry.file_name().to_string_lossy().to_string(),
                        path: entry.path().to_string_lossy().to_string(),
                        is_file: metadata.is_file(),
                        is_directory: metadata.is_dir(),
                        size: if metadata.is_file() { Some(metadata.len()) } else { None },
                        modified: Some(chrono::Utc::now()), // Simplified for now
                    });
                }
                Ok(result)
            }
            Err(_) => Err(WebContainerError::DirectoryNotFound(path.to_string())),
        }
    }

    pub async fn exists(&self, path: &str) -> Result<bool, WebContainerError> {
        let fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        Ok(fs.exists(&full_path))
    }

    pub async fn remove_file(&self, path: &str) -> Result<(), WebContainerError> {
        let mut fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        fs.remove_file(&full_path)
            .map_err(|_| WebContainerError::FileSystemError("Failed to remove file".to_string()))?;
        
        Ok(())
    }

    pub async fn remove_dir(&self, path: &str) -> Result<(), WebContainerError> {
        let mut fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        fs.remove_dir(&full_path)
            .map_err(|_| WebContainerError::FileSystemError("Failed to remove directory".to_string()))?;
        
        Ok(())
    }

    pub async fn remove_dir_all(&self, path: &str) -> Result<(), WebContainerError> {
        let mut fs = self.inner.lock().unwrap();
        let full_path = self.resolve_path(path)?;
        
        fs.remove_dir_all(&full_path)
            .map_err(|_| WebContainerError::FileSystemError("Failed to remove directory".to_string()))?;
        
        Ok(())
    }

    pub async fn copy_file(&self, from: &str, to: &str) -> Result<(), WebContainerError> {
        let content = self.read_file(from).await?;
        self.write_file(to, &content).await
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<(), WebContainerError> {
        let mut fs = self.inner.lock().unwrap();
        let from_path = self.resolve_path(from)?;
        let to_path = self.resolve_path(to)?;
        
        fs.rename(&from_path, &to_path)
            .map_err(|_| WebContainerError::FileSystemError("Failed to rename".to_string()))?;
        
        Ok(())
    }

    fn resolve_path(&self, path: &str) -> Result<PathBuf, WebContainerError> {
        let path_buf = PathBuf::from(path);
        
        if path_buf.is_absolute() {
            Ok(path_buf)
        } else {
            Ok(self.workdir.join(path_buf))
        }
    }
}

#[derive(Debug, Clone)]
pub struct MkdirOptions {
    pub recursive: bool,
}

impl Default for MkdirOptions {
    fn default() -> Self {
        Self { recursive: false }
    }
}

// JavaScript bindings for the file system
#[wasm_bindgen]
pub struct FileSystem {
    inner: VirtualFileSystem,
}

#[wasm_bindgen]
impl FileSystem {
    #[wasm_bindgen(constructor)]
    pub fn new(workdir_name: &str) -> Self {
        Self {
            inner: VirtualFileSystem::new(workdir_name),
        }
    }

    #[wasm_bindgen]
    pub async fn read_file(&self, path: &str) -> Result<js_sys::Uint8Array, JsValue> {
        let content = self.inner.read_file(path).await
            .map_err(|e| JsValue::from(e))?;
        
        let array = js_sys::Uint8Array::new_with_length(content.len() as u32);
        array.copy_from(&content);
        Ok(array)
    }

    #[wasm_bindgen]
    pub async fn read_file_to_string(&self, path: &str) -> Result<String, JsValue> {
        self.inner.read_file_to_string(path).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn write_file(&self, path: &str, content: &js_sys::Uint8Array) -> Result<(), JsValue> {
        let content_vec: Vec<u8> = content.to_vec();
        self.inner.write_file(path, &content_vec).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn write_file_string(&self, path: &str, content: &str) -> Result<(), JsValue> {
        self.inner.write_file_string(path, content).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn mkdir(&self, path: &str, options: Option<js_sys::Object>) -> Result<(), JsValue> {
        let mkdir_options = if let Some(opts) = options {
            let recursive = js_sys::Reflect::get(&opts, &"recursive".into())
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            Some(MkdirOptions { recursive })
        } else {
            None
        };
        
        self.inner.mkdir(path, mkdir_options).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn read_dir(&self, path: &str) -> Result<js_sys::Array, JsValue> {
        let entries = self.inner.read_dir(path).await
            .map_err(|e| JsValue::from(e))?;
        
        let array = js_sys::Array::new();
        for entry in entries {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"name".into(), &entry.name.into()).unwrap();
            js_sys::Reflect::set(&obj, &"path".into(), &entry.path.into()).unwrap();
            js_sys::Reflect::set(&obj, &"isFile".into(), &entry.is_file.into()).unwrap();
            js_sys::Reflect::set(&obj, &"isDirectory".into(), &entry.is_directory.into()).unwrap();
            if let Some(size) = entry.size {
                js_sys::Reflect::set(&obj, &"size".into(), &(size as f64).into()).unwrap();
            }
            array.push(&obj);
        }
        
        Ok(array)
    }

    #[wasm_bindgen]
    pub async fn exists(&self, path: &str) -> Result<bool, JsValue> {
        self.inner.exists(path).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn remove_file(&self, path: &str) -> Result<(), JsValue> {
        self.inner.remove_file(path).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn remove_dir(&self, path: &str) -> Result<(), JsValue> {
        self.inner.remove_dir(path).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn remove_dir_all(&self, path: &str) -> Result<(), JsValue> {
        self.inner.remove_dir_all(path).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn copy_file(&self, from: &str, to: &str) -> Result<(), JsValue> {
        self.inner.copy_file(from, to).await
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub async fn rename(&self, from: &str, to: &str) -> Result<(), JsValue> {
        self.inner.rename(from, to).await
            .map_err(|e| JsValue::from(e))
    }
}
