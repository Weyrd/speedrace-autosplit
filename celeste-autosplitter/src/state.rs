pub(crate) struct GameState {
    pub(crate) area: i32,
    pub(crate) mode: i32,
    pub(crate) started: bool,
    pub(crate) complete: bool,
    pub(crate) ch_cassette: bool,
    pub(crate) ch_heart: bool,
    pub(crate) ch_golden: bool,
    pub(crate) show_input_ui: bool,
    pub(crate) maddy_disabled: bool,
    pub(crate) cassettes: i32,
    pub(crate) hearts: i32,
    pub(crate) strawberries: i32,
    pub(crate) chapter_strawberries: i32,
    pub(crate) deaths: Option<i32>,
    pub(crate) dashes: Option<i32>,
    pub(crate) room: [u8; 64],
    pub(crate) room_len: usize,
    pub(crate) chapter_time_ms: i64,
    pub(crate) file_time_ms: i64,
}

impl GameState {
    pub(crate) fn room(&self) -> &[u8] {
        &self.room[..self.room_len]
    }
}
