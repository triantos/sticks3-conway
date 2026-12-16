.PHONY: simulator firmware check
simulator:
	cargo run --bin simulator

firmware:
	. "$$HOME/export-esp.sh" && cargo +esp build --release --features device --bin firmware --target xtensa-esp32s3-none-elf -Zbuild-std=core

check:
	cargo fmt --check
	cargo test
	cargo clippy -- -D warnings
