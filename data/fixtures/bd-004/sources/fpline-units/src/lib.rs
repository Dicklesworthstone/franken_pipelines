pub fn convert_unchecked_fixture(ptr: *const u64) -> u64 {
    unsafe { *ptr }
}
