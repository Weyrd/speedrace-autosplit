use alloc::format;
use asr::{settings, time::Duration, timer, Process};
use autosplit_engine::counter::{Counter, EdgeCounter};
use autosplit_engine::Game;

use crate::consts::AREA_MENU;
use crate::memory::{self, Backend};
use crate::splits::{self, RunConfig};
use crate::state::GameState;

const NEW_SESSION_MS: i64 = 1_000;

pub(crate) struct Celeste {
    exiting_chapter: bool,
    deaths: Counter,
    dashes: Counter,
    straws: Counter,
    cassettes: EdgeCounter,
    hearts: EdgeCounter,
    goldens: EdgeCounter,
    in_chapter: bool,
    last_room: ([u8; 64], usize),
    start_file_ms: i64,
    start_chapter_ms: i64,
    last_elapsed_ms: i64,
}

impl Game for Celeste {
    type State = GameState;
    type Backend = Backend;
    type Config = RunConfig;

    const PROCESS_NAME: &'static str = "Celeste.exe";

    fn new() -> Self {
        Celeste {
            exiting_chapter: false,
            deaths: Counter::new(),
            dashes: Counter::new(),
            straws: Counter::new(),
            cassettes: EdgeCounter::new(),
            hearts: EdgeCounter::new(),
            goldens: EdgeCounter::new(),
            in_chapter: false,
            last_room: ([0; 64], 0),
            start_file_ms: 0,
            start_chapter_ms: 0,
            last_elapsed_ms: 0,
        }
    }

    fn parse_config(map: &settings::Map) -> Option<RunConfig> {
        splits::parse_config(map)
    }

    fn detect_backend(&self, process: &Process) -> Option<Backend> {
        memory::find(process)
    }

    fn read_state(&mut self, process: &Process, backend: &Backend) -> Option<GameState> {
        let mut s = memory::read_state(process, backend)?;
        if s.area != AREA_MENU && s.room_len == 0 {
            (s.room, s.room_len) = self.last_room;
        }
        self.last_room = (s.room, s.room_len);
        Some(s)
    }

    fn should_start(&mut self, cfg: &RunConfig, s: &GameState, p: &GameState) -> bool {
        self.start_file_ms = s.file_time_ms;
        self.start_chapter_ms = s.chapter_time_ms;
        !(cfg.il_splits && self.should_reset(cfg, s, p))
            && splits::should_start(cfg, &mut self.exiting_chapter, s, p)
    }

    fn should_reset(&self, cfg: &RunConfig, s: &GameState, p: &GameState) -> bool {
        if cfg.il_splits {
            cfg.auto_reset && s.area == AREA_MENU
        } else {
            splits::new_file_started(s, p)
        }
    }

    fn eval(&mut self, cfg: &RunConfig, idx: usize, s: &GameState, p: &GameState) -> bool {
        splits::eval(cfg, &mut self.exiting_chapter, idx + cfg.add_amount, s, p)
    }

    fn igt(&mut self, s: &GameState, cfg: &RunConfig) -> Option<Duration> {
        let elapsed = if cfg.file_time_offset {
            s.file_time_ms - self.start_file_ms
        } else if !cfg.il_splits {
            s.file_time_ms
        } else if s.area == AREA_MENU {
            self.last_elapsed_ms
        } else {
            s.chapter_time_ms
        };
        let changed_to_zero = elapsed <= 0 && elapsed != self.last_elapsed_ms;
        self.last_elapsed_ms = elapsed;
        let offset = if cfg.chapter_splits {
            0
        } else {
            self.start_chapter_ms
        };
        (!changed_to_zero).then(|| Duration::milliseconds(elapsed - offset))
    }

    fn update_counters(&mut self, _process: &Process, _backend: &Backend, s: &GameState) {
        let in_chapter = s.area != AREA_MENU;
        if in_chapter && !self.in_chapter && s.chapter_time_ms < NEW_SESSION_MS {
            self.deaths.feed(Some(0));
            self.dashes.feed(Some(0));
        }
        self.in_chapter = in_chapter;
        self.deaths.feed(s.deaths);
        self.dashes.feed(s.dashes);
        if s.area != AREA_MENU {
            self.straws.feed(Some(s.chapter_strawberries));
            self.cassettes.feed(s.ch_cassette);
            self.hearts.feed(s.ch_heart);
            self.goldens.feed(s.ch_golden);
        }
        for (name, value) in [
            ("deaths", self.deaths.take_emit()),
            ("dashes", self.dashes.take_emit()),
            ("strawberries", self.straws.take_emit()),
            ("cassettes", self.cassettes.take_emit()),
            ("hearts", self.hearts.take_emit()),
            ("golden", self.goldens.take_emit()),
        ] {
            if let Some(v) = value {
                timer::set_variable(name, &format!("{v}"));
            }
        }
    }

    fn reset_counters(&mut self) {
        self.in_chapter = false;
        self.deaths.reset();
        self.dashes.reset();
        self.straws.reset();
        self.cassettes.reset();
        self.hearts.reset();
        self.goldens.reset();
    }

    fn reset_session(&mut self) {
        self.last_room = ([0; 64], 0);
    }

    fn reset_split_state(&mut self) {
        self.exiting_chapter = false;
    }

    #[cfg(feature = "trace")]
    fn observe(&mut self, s: &GameState, p: &GameState) {
        let changed = s.area != p.area
            || s.mode != p.mode
            || s.started != p.started
            || s.complete != p.complete
            || s.room() != p.room();
        if changed {
            let room = core::str::from_utf8(s.room()).unwrap_or("?");
            asr::print_message(&format!(
                "[trace] area={} mode={} started={} complete={} room={room:?}",
                s.area, s.mode, s.started, s.complete
            ));
        }
    }
}
