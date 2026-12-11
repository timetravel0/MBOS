//! thread: the read-only Thread view. The GUI arrives in a later task; the pure core is in lib.rs.
#![no_std]
#![no_main]

vibe_rt::entry!(main);

fn main() -> i32 {
    0
}
