# cJSON corpus

Hand-written inputs for edge cases the upstream inputs (`upstream/tests/inputs`, `upstream/fuzzing/inputs`) do not
cover. The harness also reads those two upstream directories; `.expected` files there are printer outputs, not inputs.
Only `*.json` files (and extension-less files) are loaded.
