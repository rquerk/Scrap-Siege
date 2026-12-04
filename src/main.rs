// No console window behind the game on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Drawing and shot helpers take plain coordinates.
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]

mod app;
mod arena;
mod art;
mod audio;
mod cards;
mod fx;
mod game;
mod hud;
mod icon;
mod input;
mod nav;
mod render;
mod robots;
mod view;
mod weapons;

use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Scrap Siege".to_owned(),
        window_width: 1280,
        window_height: 800,
        window_resizable: true,
        sample_count: 4,
        icon: Some(window_icon()),
        ..Default::default()
    }
}

fn window_icon() -> miniquad::conf::Icon {
    let mut i = miniquad::conf::Icon { small: [0; 16 * 16 * 4], medium: [0; 32 * 32 * 4], big: [0; 64 * 64 * 4] };
    i.small.copy_from_slice(&icon::pixels(16));
    i.medium.copy_from_slice(&icon::pixels(32));
    i.big.copy_from_slice(&icon::pixels(64));
    i
}

#[macroquad::main(window_conf)]
async fn main() {
    app::run().await;
}
