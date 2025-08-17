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
