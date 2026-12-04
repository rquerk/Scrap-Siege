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
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    app::run().await;
}
