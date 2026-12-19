use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{self, Color32, RichText};

use crate::{
	discord::ipc::{Connection, DiscordUser},
	engine::{self, Command, Engine, Event, Link},
	platform,
	profile::{self, Source},
	store::Config,
	tray,
	ui::{card, editor},
	valorant::{self, data},
};

const LIVE: Color32 = Color32::from_rgb(0x23, 0xa5, 0x5a);

/// The state both the window and the tray act on.
pub struct Shared {
	pub config: Config,
	pub engine: Engine,
	pub save_error: Option<String>,
}

pub type SharedRef = Arc<Mutex<Shared>>;

impl Shared {
	pub fn save(&mut self) {
		self.save_error = self.config.save().err().map(|err| format!("Couldn't save settings: {err}"));
	}

	pub fn start(&mut self, id: u64) {
		let Some(profile) = self.config.profile(id).cloned() else { return };
		self.engine.send(Command::Run(profile));
		self.config.running = Some(id);
		self.save();
	}

	pub fn stop(&mut self) {
		self.engine.send(Command::Stop);
		self.config.running = None;
		self.save();
	}
}

/// Shows and hides the window from anywhere: the tray, a second launch, the close button.
#[derive(Clone)]
pub struct Window {
	hwnd: Option<isize>,
	ctx: egui::Context,
}

impl Window {
	pub fn show(&self) {
		match self.hwnd {
			Some(hwnd) => platform::show_window(hwnd),
			None => {
				self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
				self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
			}
		}
		self.ctx.request_repaint();
	}

	pub fn hide(&self) {
		match self.hwnd {
			Some(hwnd) => platform::hide_window(hwnd),
			None => self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false)),
		}
	}

	pub fn is_visible(&self) -> bool {
		self.hwnd.is_none_or(platform::is_window_visible)
	}

	pub fn repaint(&self) {
		self.ctx.request_repaint();
	}
}

/// Clears the presence, removes the tray icon and exits. Main thread only.
pub fn quit(shared: &SharedRef) -> ! {
	// Take the engine's thread out under the lock, then wait for it without the
	// lock: the engine may need the lock to report a rank change while finishing.
	let thread = shared.lock().unwrap().engine.stop_thread();
	if let Some(thread) = thread {
		let _ = thread.join();
	}
	tray::remove();
	std::process::exit(0);
}

pub struct App {
	shared: SharedRef,
	window: Window,
	clients: Vec<(u8, DiscordUser)>,
	confirm_delete: Option<u64>,
}

fn window_handle(cc: &eframe::CreationContext<'_>) -> Option<isize> {
	use raw_window_handle::{HasWindowHandle, RawWindowHandle};
	match cc.window_handle().ok()?.as_raw() {
		RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
		_ => None,
	}
}

impl App {
	pub fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
		egui_extras::install_image_loaders(&cc.egui_ctx);
		cc.egui_ctx.set_visuals(egui::Visuals::dark());
		valorant::content::load(crate::store::dir().join("valorant.json"));

		let ctx = cc.egui_ctx.clone();
		let slot: Arc<OnceLock<SharedRef>> = Arc::new(OnceLock::new());
		let engine_slot = slot.clone();
		let engine_ctx = ctx.clone();
		let engine = Engine::start(config.settings.discord_user.clone(), move |event| match event {
			Event::StatusChanged => engine_ctx.request_repaint(),
			Event::RankChanged { profile, tier, rr } => {
				let Some(shared) = engine_slot.get() else { return };
				let mut shared = shared.lock().unwrap();
				if let Some(Source::Valorant(settings)) = shared.config.profile_mut(profile).map(|profile| &mut profile.source) {
					settings.tier = tier;
					settings.rr = rr;
				}
				shared.save();
				engine_ctx.request_repaint();
			}
		});

		let running = config.running;
		let shared = Arc::new(Mutex::new(Shared { config, engine, save_error: None }));
		let _ = slot.set(shared.clone());
		if let Some(id) = running {
			shared.lock().unwrap().start(id);
		}

		let window = Window { hwnd: window_handle(cc), ctx };
		let ticker = window.clone();
		std::thread::Builder::new()
			.name("presence-ticker".into())
			.spawn(move || {
				// Redraw once a second while the window is visible, so the timers tick.
				loop {
					std::thread::sleep(std::time::Duration::from_secs(1));
					if ticker.is_visible() {
						ticker.repaint();
					}
				}
			})
			.expect("spawn ticker thread");
		let shown = window.clone();
		platform::on_show_request(move || shown.show());
		tray::install(shared.clone(), window.clone());

		App { shared, window, clients: Vec::new(), confirm_delete: None }
	}

	fn top_bar(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
		let status = shared.engine.status.lock().unwrap().clone();
		ui.horizontal(|ui| {
			ui.label(RichText::new("presence").strong().size(18.0));
			ui.separator();
			let (dot, text) = match &status.link {
				Link::Idle => (Color32::GRAY, "Not showing anything".to_owned()),
				Link::Connecting => (Color32::YELLOW, "Connecting to Discord...".to_owned()),
				Link::Connected { user } => (LIVE, format!("Showing on {user}")),
				Link::Retrying(reason) => (Color32::from_rgb(0xf2, 0x3f, 0x43), format!("{reason}; retrying")),
			};
			let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
			ui.painter().circle_filled(rect.center(), 4.5, dot);
			ui.label(text);

			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				let current = shared.config.settings.discord_user.clone();
				let label = match &current {
					None => "First Discord found".to_owned(),
					Some(id) => self
						.clients
						.iter()
						.find(|(_, user)| &user.id == id)
						.map_or_else(|| "Saved account".to_owned(), |(_, user)| user.global_name.clone().unwrap_or(user.username.clone())),
				};
				let combo = egui::ComboBox::from_id_salt("discord-account").selected_text(label).show_ui(ui, |ui| {
					let mut choice = current.clone();
					ui.selectable_value(&mut choice, None, "First Discord found");
					for (_, user) in &self.clients {
						let name = match &user.global_name {
							Some(global) => format!("{global} ({})", user.username),
							None => user.username.clone(),
						};
						ui.selectable_value(&mut choice, Some(user.id.clone()), name);
					}
					choice
				});
				if combo.response.clicked() {
					self.clients = Connection::list_clients(data::TRACKER_CLIENT_ID);
				}
				if let Some(choice) = combo.inner.filter(|choice| *choice != current) {
					shared.config.settings.discord_user = choice.clone();
					shared.engine.send(Command::SetUser(choice));
				}
				ui.label("Discord account:");
			});
		});
	}

	fn profile_list(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
		ui.add_space(6.0);
		ui.label(RichText::new("Profiles").strong());
		ui.add_space(4.0);
		let running = shared.config.running;
		for profile in &shared.config.profiles {
			let selected = shared.config.selected == Some(profile.id);
			let mut name = RichText::new(&profile.name);
			if running == Some(profile.id) {
				name = name.color(LIVE);
			}
			if ui.selectable_label(selected, name).on_hover_text(if running == Some(profile.id) { "Showing on Discord" } else { "" }).clicked() {
				shared.config.selected = Some(profile.id);
			}
		}
		ui.add_space(6.0);
		ui.menu_button("New profile", |ui| {
			for (name, source) in profile::templates() {
				if ui.button(name).clicked() {
					let id = shared.config.add(name, source);
					shared.config.selected = Some(id);
					ui.close();
				}
			}
		});

		ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
			ui.add_space(6.0);
			ui.checkbox(&mut shared.config.settings.close_to_tray, "Close to tray");
			ui.label(RichText::new("Settings").strong());
		});
	}

	fn profile_view(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
		let Some(id) = shared.config.selected.filter(|id| shared.config.profile(*id).is_some()) else {
			ui.centered_and_justified(|ui| ui.label("Pick or create a profile."));
			return;
		};
		let running = shared.config.running == Some(id);
		let status = shared.engine.status.lock().unwrap().clone();

		ui.horizontal(|ui| {
			let profile = shared.config.profile_mut(id).expect("checked above");
			ui.add(egui::TextEdit::singleline(&mut profile.name).font(egui::TextStyle::Heading).desired_width(260.0));
			if running {
				if ui.button(RichText::new("Stop").size(15.0)).clicked() {
					shared.stop();
				}
			} else if ui.button(RichText::new("Start").size(15.0)).clicked() {
				shared.start(id);
			}
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				if self.confirm_delete == Some(id) {
					if ui.button("Cancel").clicked() {
						self.confirm_delete = None;
					}
					if ui.button(RichText::new("Delete").color(Color32::from_rgb(0xf2, 0x3f, 0x43))).clicked() {
						if running {
							shared.stop();
						}
						shared.config.profiles.retain(|profile| profile.id != id);
						shared.config.selected = shared.config.profiles.first().map(|profile| profile.id);
						self.confirm_delete = None;
					}
				} else if ui.button("Delete profile").clicked() {
					self.confirm_delete = Some(id);
				}
			});
		});
		ui.separator();

		let now = engine::now_ms();
		ui.columns(2, |columns| {
			egui::ScrollArea::vertical().id_salt("editor").show(&mut columns[0], |ui| {
				let profile = shared.config.profile_mut(id).expect("checked above");
				match &mut profile.source {
					Source::Custom(custom) => editor::custom(ui, custom),
					Source::Valorant(settings) => editor::valorant(ui, settings),
					Source::MarvelRivals(settings) => editor::marvel(ui, settings),
				}
			});

			let ui = &mut columns[1];
			let profile = shared.config.profile(id).expect("checked above");
			let app_name = match &profile.source {
				Source::Valorant(_) => "Valorant Tracker App",
				Source::MarvelRivals(_) => crate::marvel::APP_NAME,
				Source::Custom(custom) if custom.client_id() == crate::marvel::CLIENT_ID => crate::marvel::APP_NAME,
				Source::Custom(custom) if custom.client_id() == data::TRACKER_CLIENT_ID => "Valorant Tracker App",
				Source::Custom(_) => "Discord application",
			};
			let app_icon = (profile.client_id() == crate::marvel::CLIENT_ID).then_some(crate::marvel::APP_ICON);
			if running {
				ui.label(RichText::new("Live on Discord").strong());
				card::show(ui, status.shown.as_ref(), app_name, app_icon, now);
				if let Some(scene) = &status.scene {
					ui.label(RichText::new(scene).weak());
				}
				if let Some(error) = &status.error {
					ui.label(RichText::new(format!("Discord refused the update: {error}")).color(Color32::from_rgb(0xf2, 0x3f, 0x43)));
				}
			} else {
				ui.label(RichText::new("Preview").strong());
				let preview = match &profile.source {
					Source::Custom(custom) => Some(custom.activity(now - 376_000, now)),
					Source::Valorant(settings) => valorant::sim::preview(settings, now),
					Source::MarvelRivals(settings) => crate::marvel::preview(settings, now),
				};
				card::show(ui, preview.as_ref(), app_name, app_icon, now);
				ui.label(RichText::new("Press Start to show it on Discord.").weak());
			}
		});
	}
}

impl eframe::App for App {
	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let ctx = ui.ctx().clone();
		let shared_ref = self.shared.clone();
		let mut shared = shared_ref.lock().unwrap();

		if ctx.input(|input| input.viewport().close_requested()) && shared.config.settings.close_to_tray {
			ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
			self.window.hide();
		}

		let before = shared.config.clone();
		egui::Panel::top("top").show(ui, |ui| {
			ui.add_space(4.0);
			self.top_bar(ui, &mut shared);
			ui.add_space(4.0);
		});
		egui::Panel::left("profiles").resizable(false).exact_size(190.0).show(ui, |ui| self.profile_list(ui, &mut shared));
		egui::CentralPanel::default().show(ui, |ui| {
			if let Some(error) = &shared.save_error {
				ui.label(RichText::new(error).color(Color32::from_rgb(0xf2, 0x3f, 0x43)));
			}
			self.profile_view(ui, &mut shared);
		});

		if shared.config != before {
			if let Some(id) = shared.config.running {
				let edited = shared.config.profile(id).cloned();
				if edited.as_ref() != before.profile(id)
					&& let Some(profile) = edited
				{
					shared.engine.send(Command::Run(profile));
				}
			}
			shared.save();
		}
		tray::sync_if_changed(&shared);
	}

	fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
		let thread = self.shared.lock().unwrap().engine.stop_thread();
		if let Some(thread) = thread {
			let _ = thread.join();
		}
		tray::remove();
	}
}
