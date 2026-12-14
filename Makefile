.PHONY: build release test lint fmt clean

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

clean:
	cargo clean
