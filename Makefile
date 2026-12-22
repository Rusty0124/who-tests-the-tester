SHELL := /usr/bin/env bash
TARGET ?= stb_image
SHIMLIB := target/fastcheck/libstb_image_shim.a
.PHONY: verify verify-quick report demo baseline interop threaded upstream-tests shim workers build clean-build
build:
	cargo build --profile fastcheck -p stb_image-core -p stb_image-shim -p stb_image-harness -q
workers: build
	targets/stb_image/build_worker.sh shim $(SHIMLIB) build/stb_image/workers
baseline:
	tools/baseline.sh $(TARGET)
verify:
	tools/verify.sh $(TARGET)
verify-quick:
	tools/verify.sh $(TARGET) --quick
interop: workers
	targets/stb_image/interop/interop.sh $(SHIMLIB) evidence/stb_image
threaded: workers
	targets/stb_image/interop/threaded.sh $(SHIMLIB) evidence/stb_image
upstream-tests: workers
	targets/stb_image/upstream_tests.sh c evidence/stb_image && targets/stb_image/upstream_tests.sh shim evidence/stb_image $(SHIMLIB)
report:
	python3 -I tools/report.py
demo: workers
	tools/demo.sh $(TARGET)
