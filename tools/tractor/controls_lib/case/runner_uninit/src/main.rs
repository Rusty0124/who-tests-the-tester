#![cfg_attr(fuzzing, no_main)]

use cando2::*;

harness! {
    state: {
        value: c_int,
    },
    library: "ctl",
    symbol: "uninit_read",
    signature: unsafe extern "C" fn() -> c_int,

    fn run(&mut self) {
        self.value = unsafe { (*SYMBOL)() };
    }
}
