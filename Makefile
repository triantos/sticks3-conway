.PHONY: simulator firmware check
simulator:
	cargo run --bin simulator

firmware:
	. "$$HOME/export-esp.sh" && cargo +esp build --release --features device --bin firmware --target xtensa-esp32s3-none-elf -Zbuild-std=core,alloc

check:
	cargo fmt --check
	cargo test
	cargo clippy -- -D warnings
	python3 -B -m unittest discover -s tools

ELF = target/xtensa-esp32s3-none-elf/release/firmware
IMAGE = target/sticks3-conway.bin
.PHONY: ota-image upload
ota-image: firmware
	espflash save-image --chip esp32s3 --flash-size 8mb --partition-table partitions.csv --target-app-partition ota_0 $(ELF) $(IMAGE)
	python3 tools/upload.py --check $(IMAGE)

upload:
	python3 tools/upload.py $(IMAGE)
