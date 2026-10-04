#!/usr/bin/env bash
# Rusty Terminal — One-step build and system-wide installer
set -e

echo "🚀 Building and installing rusty-cli system-wide..."
cargo run --release -- --install
