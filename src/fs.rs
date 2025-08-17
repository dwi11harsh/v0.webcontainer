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

    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path) || self.directories.contains_key(path)
    }

    fn remove_dir_all(&mut self, path: &Path) -> Result<(), std::io::Error> {
        // Remove all files and subdirectories
        let paths_to_remove: Vec<PathBuf> = self.files.keys()
            .chain(self.directories.keys())
            .filter(|p| p.starts_with(path))
            .cloned()
            .collect();
        
        for p in paths_to_remove {
            self.files.remove(&p);
            self.directories.remove(&p);
        }
        
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        if let Some(content) = self.files.remove(from) {
            self.files.insert(to.to_path_buf(), content);
        } else if self.directories.contains_key(from) {
            self.directories.remove(from);
            self.directories.insert(to.to_path_buf(), true);
        } else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Source not found"));
        }
        Ok(())
    }

    fn remove_file(&mut self, path: &Path) -> Result<(), std::io::Error> {
        self.files.remove(path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "File not found"))?;
        Ok(())
    }

    fn remove_dir(&mut self, path: &Path) -> Result<(), std::io::Error> {
        self.directories.remove(path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "Directory not found"))?;
        Ok(())
    }
}

struct DirEntry {
    path: PathBuf,
    is_file: bool,
}

impl DirEntry {
    fn path(&self) -> &Path {
        &self.path
    }

    fn file_name(&self) -> std::ffi::OsString {
        self.path.file_name().unwrap_or_default().to_owned()
    }
}

struct Metadata {
    is_file: bool,
    is_dir: bool,
    size: Option<u64>,
}

impl VirtualFileSystem {
    pub fn new(workdir_name: &str) -> Self {
        let workdir = PathBuf::from("/home").join(workdir_name);
        let mut fs = InMemoryFileSystem::new();
        
        // Create the working directory
        fs.create_dir_all(&workdir).expect("Failed to create workdir");
        
        Self {
            inner: Arc::new(Mutex::new(fs)),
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
                        is_file: metadata.is_file,
                        is_directory: metadata.is_dir,
                        size: metadata.size,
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
#[derive(Clone)]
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

    // Internal method to get the inner filesystem for use by other modules
    pub(crate) fn get_inner(&self) -> VirtualFileSystem {
        self.inner.clone()
    }
}
