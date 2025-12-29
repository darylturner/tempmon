.PHONY: build

SOURCES := $(wildcard src/*.rs)

build: target/armv7-unknown-linux-gnueabihf/release/tempmon

target/armv7-unknown-linux-gnueabihf/release/tempmon: $(SOURCES) Cargo.toml
	cargo zigbuild --target=armv7-unknown-linux-gnueabihf --release
