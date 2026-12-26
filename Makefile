.PHONY: build release test lint fmt build-pages clean

build:
	cargo build

release:
	cargo build --release

test:
	cargo test

lint:
	cargo fmt --all -- --check
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt --all

build-pages:
	rm -rf dist
	mkdir -p dist/pkg
	cp -R web/. dist/
	cargo build --lib --release --target wasm32-unknown-unknown --features wasm
	wasm-bindgen --target web --out-dir dist/pkg target/wasm32-unknown-unknown/release/cli_shell.wasm

clean:
	cargo clean
	rm -rf dist
