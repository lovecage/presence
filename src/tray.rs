//! The tray icon and its menu. Menu clicks arrive on the main thread from the
//! OS message loop, which keeps running while the window is hidden.

use std::cell::RefCell;

use tray_icon::{
	Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
	menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::app::{Shared, Window};

const SHOW: &str = "show";
const STOP: &str = "stop";
const QUIT: &str = "quit";
const PROFILE_PREFIX: &str = "profile:";

/// What the menu shows: each profile's id and name, and the running one.
#[derive(PartialEq, Eq, Clone)]
struct MenuState {
	profiles: Vec<(u64, String)>,
	running: Option<u64>,
}

struct Tray {
	icon: TrayIcon,
	state: MenuState,
}

thread_local! {
	static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn build_menu(state: &MenuState) -> Menu {
	let menu = Menu::new();
	let _ = menu.append(&MenuItem::with_id(SHOW, "Open presence", true, None));
	let _ = menu.append(&PredefinedMenuItem::separator());
	for (id, name) in &state.profiles {
		let item = CheckMenuItem::with_id(format!("{PROFILE_PREFIX}{id}"), name, true, state.running == Some(*id), None);
		let _ = menu.append(&item);
	}
	let _ = menu.append(&PredefinedMenuItem::separator());
	let _ = menu.append(&MenuItem::with_id(STOP, "Stop presence", state.running.is_some(), None));
	let _ = menu.append(&MenuItem::with_id(QUIT, "Quit", true, None));
	menu
}

fn menu_state(shared: &Shared) -> MenuState {
	MenuState { profiles: shared.config.profiles.iter().map(|profile| (profile.id, profile.name.clone())).collect(), running: shared.config.running }
}

fn icon() -> Icon {
	let image = image::load_from_memory(crate::ICON_PNG).expect("bundled icon decodes").into_rgba8();
	let image = image::imageops::resize(&image, 32, 32, image::imageops::FilterType::Lanczos3);
	let (width, height) = image.dimensions();
	Icon::from_rgba(image.into_raw(), width, height).expect("icon has a valid size")
}

/// Creates the tray icon and routes its clicks. Call once, on the main thread.
pub fn install(shared: crate::app::SharedRef, window: Window) {
	let state = menu_state(&shared.lock().unwrap());
	let built = TrayIconBuilder::new()
		.with_icon(icon())
		.with_tooltip("presence")
		.with_menu(Box::new(build_menu(&state)))
		.with_menu_on_left_click(false)
		.build();
	let Ok(icon) = built else { return };
	TRAY.with(|tray| *tray.borrow_mut() = Some(Tray { icon, state }));

	let click_window = window.clone();
	TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
		if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
			click_window.show();
		}
	}));

	MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
		let id = event.id.0.as_str();
		match id {
			SHOW => window.show(),
			QUIT => crate::app::quit(&shared),
			STOP => {
				let mut guard = shared.lock().unwrap();
				guard.stop();
				sync(&guard);
			}
			_ => {
				let Some(profile) = id.strip_prefix(PROFILE_PREFIX).and_then(|id| id.parse::<u64>().ok()) else { return };
				let mut guard = shared.lock().unwrap();
				if guard.config.running == Some(profile) {
					guard.stop();
				} else {
					guard.start(profile);
				}
				sync(&guard);
			}
		}
		window.repaint();
	})));
}

/// Rebuilds the menu when the profiles or the running one changed. Main thread only.
pub fn sync(shared: &Shared) {
	let state = menu_state(shared);
	TRAY.with(|tray| {
		let mut tray = tray.borrow_mut();
		let Some(tray) = tray.as_mut() else { return };
		// A check item ticks itself when clicked, so rebuild even when nothing else changed.
		tray.icon.set_menu(Some(Box::new(build_menu(&state))));
		tray.state = state;
	});
}

/// Rebuilds only if something the menu shows changed.
pub fn sync_if_changed(shared: &Shared) {
	let state = menu_state(shared);
	let changed = TRAY.with(|tray| tray.borrow().as_ref().is_some_and(|tray| tray.state != state));
	if changed {
		sync(shared);
	}
}

/// Removes the icon now, so quitting never leaves a stale icon in the tray.
pub fn remove() {
	TRAY.with(|tray| tray.borrow_mut().take());
}
