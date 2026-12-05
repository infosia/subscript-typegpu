//! A6 byte-range sibling of the queue's F20 byte-pair write.

pub(crate) const NAME: &str = "subscript_typegpu_queue_write_buffer_range";
pub(crate) const C_DECL: &str = "int32_t subscript_typegpu_queue_write_buffer_range(SubscriptTypegpuQueue queue, SubscriptTypegpuBuffer buffer, uint64_t bufferOffset, uint64_t dataOffset, uint64_t size, size_t dataCount, const uint8_t* data);";

pub(crate) const RUST_EXPORT: &str = r#"/// Writes a checked source range of the caller's byte array (A6).
#[no_mangle]
pub extern "C" fn subscript_typegpu_queue_write_buffer_range(
    queue: SubscriptTypegpuQueue,
    buffer: SubscriptTypegpuBuffer,
    bufferOffset: u64,
    dataOffset: u64,
    size: u64,
    dataCount: usize,
    data: *const u8,
) -> i32 {
    if queue.is_null() || buffer.is_null() || (dataCount != 0 && data.is_null()) {
        return 2;
    }
    let Some(end) = dataOffset.checked_add(size) else {
        return 2;
    };
    if end > dataCount as u64 {
        return 2;
    }
    // SAFETY: both handles are non-null. The range fits the caller's array and
    // usize. A null pointer for an empty array stays null at offset zero.
    unsafe {
        wgpuQueueWriteBuffer(
            queue.cast(),
            buffer.cast(),
            bufferOffset,
            data.wrapping_add(dataOffset as usize).cast(),
            size as usize,
        );
    }
    1
}
"#;
