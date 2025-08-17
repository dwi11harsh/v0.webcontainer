// JavaScript wrapper for Rust WebContainer WebAssembly implementation
// This provides the same API as @webcontainer/api

import init, { WebContainer } from './pkg/rust_webcontainer.js';

let wasmInitialized = false;

// Initialize WebAssembly module
async function initializeWasm() {
    if (!wasmInitialized) {
        await init();
        wasmInitialized = true;
    }
}

// WebContainer class that matches the original API
export class RustWebContainer {
    constructor(config) {
        this.config = config;
        this.workdir = `/home/${config.workdirName || 'project'}`;
        this.fs = null;
        this.processManager = null;
        this.portMonitor = null;
        this.fileWatcher = null;
        this.eventListeners = new Map();
    }

    static async boot(config) {
        await initializeWasm();
        
        const webcontainer = new RustWebContainer(config);
        await webcontainer.initialize();
        return webcontainer;
    }

    async initialize() {
        // Initialize the Rust WebContainer
        this.rustWebContainer = await WebContainer.boot(this.config);
        
        // Set up file system
        this.fs = this.rustWebContainer.get_fs();
        
        // Set up process manager
        this.processManager = this.rustWebContainer.process_manager;
        
        // Set up port monitor
        this.portMonitor = this.rustWebContainer.port_monitor;
        
        // Set up file watcher
        this.fileWatcher = this.rustWebContainer.file_watcher;
        
        // Set up event listeners
        this.setupEventListeners();
    }

    setupEventListeners() {
        // Set up port monitoring
        this.portMonitor.on('port', (port, type, url) => {
            this.emit('port', port, type, url);
        });
    }

    // File system methods
    async spawn(command, args = [], options = {}) {
        const argsArray = Array.isArray(args) ? args : [args];
        const jsArgs = argsArray.map(arg => String(arg));
        
        const processInfo = await this.rustWebContainer.spawn(command, jsArgs, options);
        
        // Create a process object that matches the original API
        return {
            pid: processInfo.pid,
            input: processInfo.input,
            output: processInfo.output,
            exit: processInfo.exit,
            
            // Process control methods
            kill: () => {
                return this.processManager.kill(processInfo.pid);
            },
            
            resize: (options) => {
                return this.processManager.resize(processInfo.pid, options.cols, options.rows);
            }
        };
    }

    // Event handling
    on(eventType, callback) {
        if (!this.eventListeners.has(eventType)) {
            this.eventListeners.set(eventType, []);
        }
        this.eventListeners.get(eventType).push(callback);
        
        // Set up the event listener in the Rust implementation
        this.rustWebContainer.on(eventType, callback);
    }

    emit(eventType, ...args) {
        const listeners = this.eventListeners.get(eventType) || [];
        listeners.forEach(callback => {
            try {
                callback(...args);
            } catch (error) {
                console.error('Error in event listener:', error);
            }
        });
    }

    // Internal methods
    get internal() {
        return {
            watchPaths: (options) => {
                return this.fileWatcher.watch_paths(options);
            }
        };
    }

    // File system access
    get fs() {
        return {
            writeFile: async (path, content) => {
                if (typeof content === 'string') {
                    return this.fs.write_file_string(path, content);
                } else {
                    return this.fs.write_file(path, content);
                }
            },
            
            readFile: async (path) => {
                return this.fs.read_file_to_string(path);
            },
            
            mkdir: async (path, options = {}) => {
                return this.fs.mkdir(path, options);
            },
            
            readdir: async (path) => {
                return this.fs.read_dir(path);
            },
            
            exists: async (path) => {
                return this.fs.exists(path);
            },
            
            removeFile: async (path) => {
                return this.fs.remove_file(path);
            },
            
            removeDir: async (path) => {
                return this.fs.remove_dir(path);
            },
            
            removeDirAll: async (path) => {
                return this.fs.remove_dir_all(path);
            },
            
            copyFile: async (from, to) => {
                return this.fs.copy_file(from, to);
            },
            
            rename: async (from, to) => {
                return this.fs.rename(from, to);
            }
        };
    }

    // Getter for workdir
    get workdir() {
        return this.rustWebContainer.get_workdir();
    }
}

// Export the main class
export { RustWebContainer as WebContainer };

// Export individual components for advanced usage
    export { FileSystem, FileWatcherJS as FileWatcher, PortMonitorJS as PortMonitor, ProcessManagerJS as ProcessManager } from './pkg/rust_webcontainer.js';

// Export initialization function
export async function initWebContainer() {
    await initializeWasm();
    return {
        WebContainer: RustWebContainer,
        boot: RustWebContainer.boot
    };
}
