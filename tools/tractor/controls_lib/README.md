# controls_lib — library-case gate for TRACTOR T5

One C library (`case/test_case/src/ctl.c`) exposing `uninit_read` (returns an uninitialised
stack int) and `clean` (returns 42), with one cando2 `harness!` runner and one vector per
function. Used only as the pre-run gate for TRACTOR Amendment T5; not part of the corpus and not
a scored test case.

The runners depend on the corpus cando2 at `/tmp/tractor-corpus/tools/cando2` (corpus commit
37960ee08a7c644ee66e29855eca33903f702e67). Build and run:

    git status --porcelain -- tools/tractor        # must be empty
    for v in zero pattern; do
      rm -rf /tmp/ctl-$v && mkdir -p /tmp/ctl-$v
      cp -a case/test_case case/test_vectors /tmp/ctl-$v/
      cmake -S /tmp/ctl-$v/test_case -B /tmp/ctl-$v/build-ninja -G Ninja \
        -DCMAKE_C_COMPILER=clang -DCMAKE_BUILD_TYPE= \
        -DCMAKE_C_FLAGS="-O1 -g -fno-omit-frame-pointer -ftrivial-auto-var-init=$v" \
        -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
      cmake --build /tmp/ctl-$v/build-ninja
    done
    RUSTUP_TOOLCHAIN=1.94.1 cargo build --release
    for v in zero pattern; do
      LD_PRELOAD=/tmp/tractor-shim/libtractorheap.so TRACTOR_FILL=$v \
        ./target/release/_ctl_uninit_cando_librunner -l verbose -v uninit.json -t /tmp/ctl-$v lib
      LD_PRELOAD=/tmp/tractor-shim/libtractorheap.so TRACTOR_FILL=$v \
        ./target/release/_ctl_clean_cando_librunner  -l verbose -v clean.json  -t /tmp/ctl-$v lib
    done

Expected: `uninit_read` returns 0 under zero and 0xAAAAAAAA (-1431655766) under pattern; `clean`
returns 42 under both. Any other outcome aborts the T5 run.
