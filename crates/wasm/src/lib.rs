use std::cell::RefCell;
use virazh_game::Game;
use virazh_render::Renderer;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

thread_local! {
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
}

fn with_game<R>(f: impl FnOnce(&mut Game) -> R, fallback: R) -> R {
    GAME.with(|g| match g.borrow_mut().as_mut() {
        Some(game) => f(game),
        None => fallback,
    })
}

fn js_err(e: String) -> JsValue {
    JsValue::from_str(&e)
}

#[wasm_bindgen]
pub async fn init(canvas: HtmlCanvasElement) -> Result<(), JsValue> {
    let renderer = Renderer::new(canvas).await.map_err(js_err)?;
    let game = Game::new(renderer);
    GAME.with(|g| *g.borrow_mut() = Some(game));
    Ok(())
}

#[wasm_bindgen]
pub fn frame(dt_ms: f32) {
    with_game(|g| g.frame(dt_ms), ());
}

#[wasm_bindgen]
pub fn fast_forward(seconds: f32) {
    with_game(|g| g.fast_forward(seconds), ());
}

#[wasm_bindgen]
pub fn resize(w: u32, h: u32) {
    with_game(|g| g.resize(w, h), ());
}

#[wasm_bindgen]
pub fn set_input(steer: f32, nitro: bool, brake: bool) {
    with_game(|g| g.set_input(steer, nitro, brake), ());
}

#[wasm_bindgen]
pub fn set_laps(laps: u32) {
    with_game(|g| g.set_laps(laps), ());
}

#[wasm_bindgen]
pub fn set_difficulty(level: u32) {
    with_game(|g| g.set_difficulty_level(level), ());
}

#[wasm_bindgen]
pub fn start_race() {
    with_game(|g| g.start_race(), ());
}

#[wasm_bindgen]
pub fn finish_now() {
    with_game(|g| g.finish_now(), ());
}

#[wasm_bindgen]
pub fn elimination_tick() -> i32 {
    with_game(|g| g.elimination_tick(), 3)
}

#[wasm_bindgen]
pub fn pause() {
    with_game(|g| g.pause(), ());
}

#[wasm_bindgen]
pub fn resume() {
    with_game(|g| g.resume(), ());
}

#[wasm_bindgen]
pub fn to_menu() {
    with_game(|g| g.to_menu(), ());
}

#[wasm_bindgen]
pub fn hud_json() -> String {
    with_game(|g| g.hud_json(), "{\"scene\":\"menu\"}".to_string())
}

#[wasm_bindgen]
pub fn events_json() -> String {
    with_game(|g| g.events_json(), "[]".to_string())
}

#[wasm_bindgen]
pub fn info() -> String {
    with_game(|g| g.info(), String::new())
}

#[wasm_bindgen]
pub fn dbg_json() -> String {
    with_game(|g| g.dbg_json(), "{}".to_string())
}

#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn load_car(id: u32, vcar: &[u8], rgba: &[u8], w: u32, h: u32, detail: &[u8], dw: u32, dh: u32) -> Result<(), JsValue> {
    with_game(|g| g.load_car(id, vcar, rgba, w, h, detail, dw, dh).map_err(js_err), Ok(()))
}

#[wasm_bindgen]
pub fn load_props(data: &[u8]) -> Result<u32, JsValue> {
    virazh_render::props::set_props(data)
        .map(|n| n as u32)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn load_textures(data: &[u8]) -> Result<u32, JsValue> {
    virazh_render::texpack::set_pack(data)
        .map(|n| n as u32)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn select_map(id: u32) {
    with_game(|g| g.select_track(id as usize), ());
}

#[wasm_bindgen]
pub fn select_seed_track(seed: u32) {
    with_game(|g| g.select_seed_track(seed), ());
}

#[wasm_bindgen]
pub fn seed_info_json(seed: u32) -> String {
    virazh_game::Game::seed_info_json(seed)
}

#[wasm_bindgen]
pub fn track_shape_json() -> String {
    with_game(|g| g.track_shape_json(), "{}".to_string())
}

#[wasm_bindgen]
pub fn maps_json() -> String {
    virazh_game::Game::maps_json()
}

#[wasm_bindgen]
pub fn map_shape_json(id: u32) -> String {
    virazh_game::Game::map_shape_json(id as usize)
}

#[wasm_bindgen]
pub fn set_lineup(a: u32, b: u32, c: u32, d: u32) {
    with_game(|g| g.set_lineup([a, b, c, d]), ());
}

#[wasm_bindgen]
pub fn set_tuning(speed: f32, accel: f32, handling: f32, nitro: f32, brake: f32) {
    with_game(|g| g.set_tuning(speed, accel, handling, nitro, brake), ());
}

#[wasm_bindgen]
pub fn set_paint(id: u32, r: f32, g: f32, b: f32, a: f32) {
    with_game(|game| game.set_paint(id, r, g, b, a), ());
}

#[wasm_bindgen]
pub fn set_rim(id: u32, r: f32, g: f32, b: f32, a: f32) {
    with_game(|game| game.set_rim(id, r, g, b, a), ());
}

#[wasm_bindgen]
pub fn set_showroom(car_id: i32) {
    with_game(|g| g.set_showroom(car_id), ());
}

#[wasm_bindgen]
pub fn set_neon(id: u32, r: f32, g: f32, b: f32, a: f32) {
    with_game(|game| game.set_neon(id, r, g, b, a), ());
}

#[wasm_bindgen]
pub fn set_fx(reduce_shake: bool) {
    with_game(|g| g.set_fx(reduce_shake), ());
}

#[wasm_bindgen]
pub fn set_quality(q: u8) {
    with_game(|g| g.set_quality(q), ());
}

#[wasm_bindgen]
pub fn set_hd(on: bool) {
    with_game(|g| g.set_hd(on), ());
}

#[wasm_bindgen]
pub fn set_ghost(flat: &[f32]) {
    with_game(|g| g.set_ghost(flat), ());
}

#[wasm_bindgen]
pub fn audio_json() -> String {
    with_game(|g| g.audio_json(), "{}".to_string())
}

#[wasm_bindgen]
pub fn audio_cue(id: &str) -> bool {
    with_game(|g| g.audio_cue(id), false)
}

#[wasm_bindgen]
pub fn set_settings(json: &str) -> String {
    with_game(|g| g.set_settings(json), "{}".to_string())
}

#[wasm_bindgen]
pub fn settings_json() -> String {
    with_game(|g| g.settings_json(), "{}".to_string())
}

#[wasm_bindgen]
pub fn plugins_json() -> String {
    with_game(|g| g.plugins_json(), "[]".to_string())
}
