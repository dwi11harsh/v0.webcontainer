# Building a Rust WebContainer from Scratch: Part 2 - Virtual File System

## Step 3: Virtual File System Implementation

The virtual file system is the foundation of our WebContainer. It provides an in-memory file system that mimics real file system operations but stores everything in memory.

### Understanding the Virtual File System

**Key Concepts:**

- **In-Memory Storage**: All files and directories are stored in memory using Rust's `HashMap`
- **Path Resolution**: Handles both absolute and relative paths
- **Thread Safety**: Uses `Arc<Mutex<>>` for safe concurrent access
- **WebAssembly Integration**: Exposes Rust functions to JavaScript

### Implementation: src/fs.rs

Create `src/fs.rs` with the complete virtual file system implementation:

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

    fn copy_file(&mut self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        let content = self.read_file(from)?;
        self.write_file(to, &content)?;
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        if self.files.contains_key(from) {
            let content = self.files.remove(from).unwrap();
            self.write_file(to, &content)?;
        } else if self.directories.contains_key(from) {
            // For directories, we need to move all files recursively
            // This is a simplified implementation
            self.directories.remove(from);
            self.directories.insert(to.to_path_buf(), true);
        } else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Source not found"));
        }
        Ok(())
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

    pub fn copy_file(&self, from: &str, to: &str) -> Result<(), WebContainerError> {
        let from_path = self.resolve_path(from)?;
        let to_path = self.resolve_path(to)?;
        let mut fs = self.inner.lock().unwrap();
        fs.copy_file(&from_path, &to_path)
            .map_err(|e| WebContainerError::FileSystemError(e.to_string()))
    }

    pub fn rename(&self, from: &str, to: &str) -> Result<(), WebContainerError> {
        let from_path = self.resolve_path(from)?;
        let to_path = self.resolve_path(to)?;
        let mut fs = self.inner.lock().unwrap();
        fs.rename(&from_path, &to_path)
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

    pub fn get_workdir(&self) -> String {
        self.workdir.to_string_lossy().to_string()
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

    #[wasm_bindgen]
    pub fn copy_file(&self, from: &str, to: &str) -> Result<(), JsValue> {
        self.inner.copy_file(from, to).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn rename(&self, from: &str, to: &str) -> Result<(), JsValue> {
        self.inner.rename(from, to).map_err(|e| e.into())
    }

    #[wasm_bindgen]
    pub fn get_workdir(&self) -> String {
        self.inner.get_workdir()
    }
}
```

### Key Features of the Virtual File System

1. **In-Memory Storage**: Uses `HashMap<PathBuf, Vec<u8>>` for files and `HashMap<PathBuf, bool>` for directories
2. **Thread Safety**: Wraps the file system in `Arc<Mutex<>>` for safe concurrent access
3. **Path Resolution**: Handles both absolute and relative paths, with working directory support
4. **Security**: Prevents path traversal attacks by blocking `..` in paths
5. **WebAssembly Integration**: Exposes all operations to JavaScript via `wasm-bindgen`

### Testing the File System

Create a simple test to verify the file system works:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_system_basic_operations() {
        let fs = VirtualFileSystem::new("/test");

        // Test file operations
        assert!(fs.write_file("test.txt", b"Hello, World!").is_ok());
        assert!(fs.exists("test.txt").unwrap());

        let content = fs.read_file("test.txt").unwrap();
        assert_eq!(content, b"Hello, World!");

        // Test directory operations
        assert!(fs.mkdir("subdir", false).is_ok());
        assert!(fs.exists("subdir").unwrap());

        // Test listing directory
        let entries = fs.readdir(".").unwrap();
        assert_eq!(entries.len(), 2); // test.txt and subdir
    }

    #[test]
    fn test_path_traversal_protection() {
        let fs = VirtualFileSystem::new("/test");

        // This should fail due to path traversal protection
        assert!(fs.write_file("../outside.txt", b"test").is_err());
    }
}
```

### Understanding the Implementation

**Data Structures:**

- `VirtualFileSystem`: Main interface that wraps the in-memory file system
- `InMemoryFileSystem`: Core implementation using HashMaps
- `DirEntry`: Represents a directory entry (file or directory)
- `Metadata`: File metadata (size, type, etc.)

**Key Methods:**

- `write_file()`: Creates or overwrites a file
- `read_file()`: Reads file content as bytes
- `mkdir()`: Creates directories (with recursive option)
- `readdir()`: Lists directory contents
- `exists()`: Checks if path exists
- `remove_file()` / `remove_dir()`: Deletes files/directories
- `copy_file()` / `rename()`: File operations

**WebAssembly Integration:**

- `FileSystem` struct with `#[wasm_bindgen]` attributes
- Methods exposed to JavaScript
- Error handling with `JsValue` conversion
- Array and Object creation for JavaScript compatibility

### Usage from JavaScript

Once built, you can use the file system from JavaScript:

```javascript
import { FileSystem } from "./pkg/rust_webcontainer.js";

const fs = new FileSystem("/home/user");

// Write a file
fs.write_file("test.txt", new TextEncoder().encode("Hello, World!"));

// Read a file
const content = fs.read_file("test.txt");
console.log(new TextDecoder().decode(content)); // "Hello, World!"

// Create directory
fs.mkdir("subdir", true);

// List directory
const entries = fs.readdir(".");
console.log(entries); // Array of file/directory objects
```

## Next Steps

In the next part, we'll implement:

- Process Management (process.rs)
- File Watching System (watcher.rs)
- Port Monitoring (ports.rs)
- Main WebContainer Integration (lib.rs)

The virtual file system provides the foundation for all other components. Processes will read from and write to this file system, the file watcher will monitor changes, and the main WebContainer will coordinate all operations.
