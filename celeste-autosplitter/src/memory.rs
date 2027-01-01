use alloc::vec;
use asr::{signature::Signature, Address, MemoryRangeFlags, PointerSize, Process};
use autosplit_engine::dotnet::{read_net_string, read_ptr};

use crate::state::GameState;

const VAN_XNA: Signature<21> =
    Signature::new("83 C6 04 F3 0F 7E 06 66 0F D6 07 8B CB FF 15 ?? ?? ?? ?? 8D 15");
const VAN_OPENGL: Signature<19> =
    Signature::new("8B 55 F0 8B 45 E8 8D 52 74 E8 ?? ?? ?? ?? 8B 45 F0 8D 15");
const VAN_OPENGL14: Signature<17> =
    Signature::new("68 38 04 00 00 68 C0 03 00 00 68 1C 02 00 00 FF 35");
const VAN_ITCH: Signature<21> =
    Signature::new("8D 56 74 E8 ?? ?? ?? ?? 8D 15 ?? ?? ?? ?? E8 ?? ?? ?? ?? C6 05");
const VAN_INFO_FROM_TITLE: u64 = 0x1C;

const EVEREST_TITLE: u64 = 0xE8;
const EVEREST_INFO: u64 = 0x118;
const EVEREST_ASSEMBLY_DIRECTORY_FROM_SLOT: usize = 5;
const EVEREST_MAX_ROOT_RANGE: u64 = 4 << 20;

const MIN_LEVEL_SIZE: u32 = 0x100;
const TICKS_PER_MS: i64 = 10_000;
const MAX_SESSION_DRIFT: u64 = 1_000 * TICKS_PER_MS as u64;

struct Layout {
    pointer: PointerSize,
    scene: u64,
    overworld_size: u32,
    show_input_ui: u64,
    maddy: u64,
    maddy_disabled: u64,
    session: u64,
    session_time: u64,
    deaths: u64,
    dashes: u64,
    golden: u64,
    level: u64,
    chapter_time: u64,
    file_time: u64,
    chapter: u64,
    mode: u64,
    chapter_strawberries: u64,
    strawberries: u64,
    cassettes: u64,
    hearts: u64,
    started: u64,
    complete: u64,
    ch_cassette: u64,
    ch_heart: u64,
}

const VANILLA: Layout = Layout {
    pointer: PointerSize::Bit32,
    scene: 0x98,
    overworld_size: 100,
    show_input_ui: 0x2B,
    maddy: 0x4C,
    maddy_disabled: 0x4D,
    session: 0x2C,
    session_time: 0x4,
    deaths: 0x40,
    dashes: 0x44,
    golden: 0x68,
    level: 0x14,
    chapter_time: 0x4,
    file_time: 0xC,
    chapter: 0x18,
    mode: 0x1C,
    chapter_strawberries: 0x20,
    strawberries: 0x24,
    cassettes: 0x28,
    hearts: 0x2C,
    started: 0x31,
    complete: 0x32,
    ch_cassette: 0x33,
    ch_heart: 0x34,
};

const EVEREST: Layout = Layout {
    pointer: PointerSize::Bit64,
    scene: 0xF8,
    overworld_size: 184,
    show_input_ui: 0x4B,
    maddy: 0x90,
    maddy_disabled: 0x99,
    session: 0x50,
    session_time: 0x78,
    deaths: 0x80,
    dashes: 0x84,
    golden: 0xA8,
    level: 0x8,
    chapter_time: 0x10,
    file_time: 0x18,
    chapter: 0x20,
    mode: 0x24,
    chapter_strawberries: 0x28,
    strawberries: 0x2C,
    cassettes: 0x30,
    hearts: 0x34,
    started: 0x39,
    complete: 0x3A,
    ch_cassette: 0x3B,
    ch_heart: 0x3C,
};

pub(crate) struct Backend {
    layout: &'static Layout,
    slot: Address,
    info: u64,
    info_table: Address,
}

impl Backend {
    fn new(process: &Process, layout: &'static Layout, slot: Address, info: u64) -> Option<Self> {
        let ptr = |addr| read_ptr(process, addr, layout.pointer);
        let info_table = ptr(slot)
            .and_then(|instance| ptr(instance + info))
            .and_then(ptr)?;
        Some(Backend {
            layout,
            slot,
            info,
            info_table,
        })
    }
}

fn is_title(process: &Process, field: Address, size: PointerSize) -> bool {
    let mut buf = [0u8; 64];
    read_ptr(process, field, size)
        .is_some_and(|s| read_net_string(process, s, size, &mut buf) == b"Celeste")
}

fn is_heap_pointer(p: u64) -> bool {
    (0x1_0000..0x8000_0000_0000).contains(&p) && p.is_multiple_of(8)
}

fn is_engine(process: &Process, slots: &[u64]) -> bool {
    let (engine, graphics) = (slots[0], slots[1]);
    let directory = slots[EVEREST_ASSEMBLY_DIRECTORY_FROM_SLOT];
    let word = |addr: u64| process.read::<u64>(Address::new(addr)).ok();
    engine != graphics
        && [engine, graphics, directory]
            .into_iter()
            .all(is_heap_pointer)
        && word(graphics + 8) == Some(engine)
        && is_title(
            process,
            Address::new(engine + EVEREST_TITLE),
            PointerSize::Bit64,
        )
        && word(engine + EVEREST_TITLE).and_then(word) == word(directory)
}

fn find_everest(process: &Process) -> Option<Backend> {
    for range in process.memory_ranges() {
        let Ok((base, size)) = range.range() else {
            continue;
        };
        let is_data = range.flags().map_or(true, |f| {
            f.contains(MemoryRangeFlags::WRITE) && !f.contains(MemoryRangeFlags::EXECUTE)
        });
        if !is_data || size > EVEREST_MAX_ROOT_RANGE {
            continue;
        }
        let mut words = vec![0u64; size as usize / 8];
        if process.read_into_slice(base, &mut words).is_err() {
            continue;
        }
        if let Some(i) = words
            .windows(EVEREST_ASSEMBLY_DIRECTORY_FROM_SLOT + 1)
            .position(|slots| is_engine(process, slots))
        {
            let slot = base + i as u64 * 8;
            asr::print_message(&alloc::format!(
                "Everest: Instance slot @ {:X}",
                slot.value()
            ));
            return Backend::new(process, &EVEREST, slot, EVEREST_INFO);
        }
    }
    None
}

fn find_title_offset(process: &Process, instance: Address) -> Option<u64> {
    let mt = read_ptr(process, instance, PointerSize::Bit32)?;
    let size = process.read::<u32>(mt + 4u32).ok()?;
    if !(8..=0x1000).contains(&size) {
        return None;
    }
    let mut offs = (size as u64) - 4;
    while offs >= 4 {
        if is_title(process, instance + offs, PointerSize::Bit32) {
            return Some(offs);
        }
        offs -= 4;
    }
    None
}

fn scan_vanilla_sig(process: &Process) -> Option<Address> {
    for range in process.memory_ranges() {
        let Ok(r) = range.range() else { continue };
        let is_jit = range
            .flags()
            .map(|f| f.contains(MemoryRangeFlags::EXECUTE | MemoryRangeFlags::WRITE))
            .unwrap_or(true);
        if !is_jit {
            continue;
        }
        let found = VAN_XNA
            .scan_process_range(process, r)
            .map(|a| a + 21u32)
            .or_else(|| VAN_OPENGL.scan_process_range(process, r).map(|a| a + 19u32))
            .or_else(|| VAN_ITCH.scan_process_range(process, r).map(|a| a + 10u32))
            .or_else(|| {
                VAN_OPENGL14
                    .scan_process_range(process, r)
                    .map(|a| a + 99u32)
            });
        if let Some(operand_addr) = found {
            if let Some(static_addr) = read_ptr(process, operand_addr, PointerSize::Bit32) {
                return Some(static_addr);
            }
        }
    }
    None
}

fn find_vanilla(process: &Process) -> Option<Backend> {
    let slot = scan_vanilla_sig(process)?;
    let instance = read_ptr(process, slot, PointerSize::Bit32)?;
    let title = find_title_offset(process, instance)?;
    asr::print_message(&alloc::format!(
        "Vanilla: Instance static @ {:X}, Title offs {:X}",
        slot.value(),
        title
    ));
    Backend::new(process, &VANILLA, slot, title + VAN_INFO_FROM_TITLE)
}

pub(crate) fn find(process: &Process) -> Option<Backend> {
    find_everest(process).or_else(|| find_vanilla(process))
}

pub(crate) fn read_state(process: &Process, backend: &Backend) -> Option<GameState> {
    let l = backend.layout;
    let ptr = |addr: Address| read_ptr(process, addr, l.pointer);
    let instance = ptr(backend.slot)?;
    let info = ptr(instance + backend.info)?;
    let is_in_place =
        || ptr(instance + backend.info) == Some(info) && ptr(info) == Some(backend.info_table);
    if !is_in_place() {
        return None;
    }
    let int = |offset: u64| process.read::<i32>(info + offset).ok();
    let flag = |offset: u64| process.read::<u8>(info + offset).ok().map(|b| b != 0);
    let millis = |offset: u64| {
        process
            .read::<i64>(info + offset)
            .ok()
            .map(|t| t / TICKS_PER_MS)
    };

    let byte = |addr: Address| process.read::<u8>(addr).is_ok_and(|b| b != 0);
    let scene = ptr(instance + l.scene);
    let size = scene
        .and_then(ptr)
        .map(|table| Address::new(table.value() & !3))
        .and_then(|table| process.read::<u32>(table + 4u32).ok())
        .unwrap_or(0);
    let overworld = scene.filter(|_| size == l.overworld_size);

    let started = flag(l.started)?;
    let session = scene
        .filter(|_| started && size > MIN_LEVEL_SIZE)
        .and_then(|level| ptr(level + l.session));
    if let Some(session) = session {
        let time = |addr: Address| process.read::<i64>(addr).ok();
        let drift = time(session + l.session_time)?.abs_diff(time(info + l.chapter_time)?);
        if drift > MAX_SESSION_DRIFT {
            return None;
        }
    }
    let count = |offset: u64| session.and_then(|s| process.read::<i32>(s + offset).ok());

    let mut room = [0u8; 64];
    let mut buf = [0u8; 64];
    let name = ptr(info + l.level).map_or(&[][..], |s| {
        read_net_string(process, s, l.pointer, &mut buf)
    });
    room[..name.len()].copy_from_slice(name);

    let state = GameState {
        area: int(l.chapter)?,
        mode: int(l.mode)?,
        started,
        complete: flag(l.complete)?,
        ch_cassette: flag(l.ch_cassette)?,
        ch_heart: flag(l.ch_heart)?,
        ch_golden: session.is_some_and(|s| byte(s + l.golden)),
        show_input_ui: overworld.is_some_and(|o| byte(o + l.show_input_ui)),
        maddy_disabled: overworld
            .and_then(|o| ptr(o + l.maddy))
            .is_some_and(|maddy| byte(maddy + l.maddy_disabled)),
        cassettes: int(l.cassettes)?,
        hearts: int(l.hearts)?,
        strawberries: int(l.strawberries)?,
        chapter_strawberries: int(l.chapter_strawberries)?,
        deaths: count(l.deaths),
        dashes: count(l.dashes),
        room,
        room_len: name.len(),
        chapter_time_ms: millis(l.chapter_time)?,
        file_time_ms: millis(l.file_time)?,
    };
    is_in_place().then_some(state)
}
