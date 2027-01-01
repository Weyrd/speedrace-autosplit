//!  tick loop

use asr::{
    future::next_tick,
    settings,
    timer::{self, TimerState},
    Process,
};

use crate::Game;

// ~5s of failed reads
const STALE_TICKS: u32 = 600;

pub async fn run<G: Game>() {
    asr::print_message("Speedrace autosplitter loaded");
    let mut game = G::new();

    loop {
        let process = Process::wait_attach(G::PROCESS_NAME).await;
        asr::print_message("Attached to process");

        process
            .until_closes(async {
                let cfg = loop {
                    if let Some(cfg) = G::parse_config(&settings::Map::load()) {
                        break cfg;
                    }
                    next_tick().await;
                };

                'redetect: loop {
                    let backend = loop {
                        if let Some(b) = game.detect_backend(&process) {
                            break b;
                        }
                        // game data not up yet -> retry ~1s
                        for _ in 0..120 {
                            next_tick().await;
                        }
                    };

                    game.reset_session();

                    let mut last: Option<G::State> = None;
                    let mut last_idx: Option<usize> = None;
                    let mut stale = 0u32;

                    loop {
                        let Some(state) = game.read_state(&process, &backend) else {
                            stale += 1;
                            if stale >= STALE_TICKS {
                                asr::print_message("Pointers stale, re-detecting");
                                continue 'redetect;
                            }
                            next_tick().await;
                            continue;
                        };
                        stale = 0;

                        if let Some(prev) = &last {
                            game.observe(&state, prev);
                            match timer::state() {
                                TimerState::NotRunning => {
                                    game.reset_counters();
                                    game.reset_split_state();
                                    if game.should_start(&cfg, &state, prev) {
                                        timer::start();
                                    }
                                }
                                TimerState::Running => {
                                    let reset = game.should_reset(&cfg, &state, prev);
                                    if reset {
                                        timer::reset();
                                    }
                                    if reset && timer::state() == TimerState::NotRunning {
                                        game.reset_counters();
                                        game.reset_split_state();
                                        last_idx = None;
                                        if game.should_start(&cfg, &state, prev) {
                                            timer::start();
                                        }
                                    } else {
                                        let idx =
                                            timer::current_split_index().unwrap_or(0) as usize;
                                        if last_idx != Some(idx) {
                                            game.reset_split_state();
                                            last_idx = Some(idx);
                                        }
                                        game.update_counters(&process, &backend, &state);
                                        if game.eval(&cfg, idx, &state, prev) {
                                            timer::split();
                                            game.reset_split_state();
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }

                        if let Some(igt) = game.igt(&state, &cfg) {
                            timer::set_game_time(igt);
                        }

                        last = Some(state);
                        next_tick().await;
                    }
                }
            })
            .await;

        asr::print_message("Process closed");
    }
}
