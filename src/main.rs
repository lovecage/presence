#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod discord;
mod engine;
mod marvel;
mod platform;
mod profile;
mod store;
mod tray;
mod ui;
mod valorant;

use eframe::egui;

pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn main() -> eframe::Result {
	if !platform::claim_single_instance() {
		return Ok(());
	}
	let config = store::Config::load();

	let mut viewport = egui::ViewportBuilder::default().with_title("presence").with_inner_size([960.0, 640.0]).with_min_inner_size([760.0, 480.0]);
	if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
		viewport = viewport.with_icon(icon);
	}
	let options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Glow, ..Default::default() };
	eframe::run_native("presence", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, config)))))
}
