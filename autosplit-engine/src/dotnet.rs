use asr::{Address, PointerSize, Process};

pub fn read_ptr(process: &Process, addr: Address, size: PointerSize) -> Option<Address> {
    process
        .read_pointer(addr, size)
        .ok()
        .filter(|a| !a.is_null())
}

pub fn read_net_string<'b>(
    process: &Process,
    obj: Address,
    size: PointerSize,
    buf: &'b mut [u8; 64],
) -> &'b [u8] {
    let header = size as u64;
    let Ok(len) = process.read::<i32>(obj + header) else {
        return &[];
    };
    if len <= 0 || len > 64 {
        return &[];
    }
    let len = len as usize;
    let mut units = [0u16; 64];
    if process
        .read_into_slice(obj + header + 4, &mut units[..len])
        .is_err()
    {
        return &[];
    }
    for i in 0..len {
        buf[i] = if units[i] < 128 { units[i] as u8 } else { b'?' };
    }
    &buf[..len]
}
