.PHONY: all build run test check clean

all: build

build:
	cargo build --release

run:
	cargo run --release -- status

test:
	cargo test -- --nocapture

check:
	cargo check

clean:
	cargo clean
