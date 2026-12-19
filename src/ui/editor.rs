//! The forms that edit a profile in place. Each returns nothing: the caller
//! compares the profile before and after the frame to see what changed.

use eframe::egui::{self, RichText};

use crate::{
	discord::{Button, Kind},
	profile::{CustomPresence, Timer},
	valorant::{self, content, data},
};

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
	ui.label(label);
	ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
	ui.end_row();
}

fn section(ui: &mut egui::Ui, title: &str) {
	ui.add_space(10.0);
	ui.label(RichText::new(title).strong().size(15.0));
	ui.add_space(2.0);
}

pub fn custom(ui: &mut egui::Ui, presence: &mut CustomPresence) {
	section(ui, "Text");
	egui::Grid::new("custom-text").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
		ui.label("Type");
		egui::ComboBox::from_id_salt("kind").selected_text(presence.kind.label()).show_ui(ui, |ui| {
			for kind in Kind::ALL {
				ui.selectable_value(&mut presence.kind, kind, kind.label());
			}
		});
		ui.end_row();
		field(ui, "Title", &mut presence.title, "the Discord application's name");
		field(ui, "Details", &mut presence.details, "first line");
		field(ui, "State", &mut presence.state, "second line");
	});

	section(ui, "Timer");
	ui.horizontal(|ui| {
		let minutes = match presence.timer {
			Timer::Countdown { minutes } => minutes,
			_ => 30,
		};
		ui.radio_value(&mut presence.timer, Timer::None, "None");
		ui.radio_value(&mut presence.timer, Timer::Elapsed, "Elapsed");
		if ui.radio(matches!(presence.timer, Timer::Countdown { .. }), "Countdown").clicked() {
			presence.timer = Timer::Countdown { minutes };
		}
		if let Timer::Countdown { minutes } = &mut presence.timer {
			ui.add(egui::DragValue::new(minutes).range(1..=1440).suffix(" min"));
		}
	});

	section(ui, "Images");
	ui.label(RichText::new("An https:// link, or the key of an image uploaded to the Discord application.").weak());
	egui::Grid::new("custom-images").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
		field(ui, "Large image", &mut presence.large_image, "https://...");
		field(ui, "Large hover", &mut presence.large_text, "shown on hover");
		field(ui, "Small image", &mut presence.small_image, "https://...");
		field(ui, "Small hover", &mut presence.small_text, "shown on hover");
	});

	section(ui, "Party");
	ui.horizontal(|ui| {
		let mut on = presence.party.is_some();
		if ui.checkbox(&mut on, "Show party size").changed() {
			presence.party = on.then_some([1, 5]);
		}
		if let Some([current, max]) = &mut presence.party {
			ui.add(egui::DragValue::new(current).range(1..=*max));
			ui.label("of");
			ui.add(egui::DragValue::new(max).range(1..=100));
		}
	});

	section(ui, "Buttons");
	ui.label(RichText::new("Up to two. Discord shows them to other people, not to you.").weak());
	let mut remove = None;
	for (index, button) in presence.buttons.iter_mut().enumerate() {
		ui.horizontal(|ui| {
			ui.add(egui::TextEdit::singleline(&mut button.label).hint_text("label").desired_width(140.0));
			ui.add(egui::TextEdit::singleline(&mut button.url).hint_text("https://...").desired_width(220.0));
			if ui.small_button("Remove").clicked() {
				remove = Some(index);
			}
		});
	}
	if let Some(index) = remove {
		presence.buttons.remove(index);
	}
	if presence.buttons.len() < 2 && ui.button("Add button").clicked() {
		presence.buttons.push(Button::default());
	}

	section(ui, "Discord application");
	egui::Grid::new("custom-app").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
		field(ui, "Application ID", &mut presence.client_id, "blank uses the built-in one");
	});
}

pub fn valorant(ui: &mut egui::Ui, settings: &mut valorant::Settings) {
	let content = content::current();

	section(ui, "Agent");
	ui.label(RichText::new("Picked at random each match from the ticked agents. None ticked means any agent.").weak());
	egui::Grid::new("agents").num_columns(5).spacing([8.0, 4.0]).show(ui, |ui| {
		for (index, agent) in content.agents.iter().enumerate() {
			let mut on = settings.agents.contains(agent);
			if ui.checkbox(&mut on, agent.as_str()).changed() {
				if on {
					settings.agents.push(agent.clone());
				} else {
					settings.agents.retain(|name| name != agent);
				}
			}
			if index % 5 == 4 {
				ui.end_row();
			}
		}
	});

	section(ui, "Party");
	ui.horizontal(|ui| {
		ui.label("Party size from");
		ui.add(egui::DragValue::new(&mut settings.party_min).range(1..=data::PARTY_MAX));
		ui.label("to");
		ui.add(egui::DragValue::new(&mut settings.party_max).range(settings.party_min..=data::PARTY_MAX));
	});
	settings.party_max = settings.party_max.max(settings.party_min);

	section(ui, "Rank");
	ui.horizontal(|ui| {
		egui::ComboBox::from_id_salt("rank").selected_text(data::rank_name(settings.tier)).height(400.0).show_ui(ui, |ui| {
			for (tier, name) in data::RANKS {
				ui.selectable_value(&mut settings.tier, *tier, *name);
			}
		});
		if settings.tier != 0 {
			ui.add(egui::Slider::new(&mut settings.rr, 0..=99).suffix(" RR"));
		}
	});
	ui.checkbox(&mut settings.rank_moves, "Competitive wins and losses change the rank");

	section(ui, "Modes");
	ui.label(RichText::new("How often each mode is queued, relative to the others.").weak());
	egui::Grid::new("modes").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
		for entry in &mut settings.modes {
			let name = data::mode(&entry.id).map_or(entry.id.as_str(), |mode| mode.name);
			ui.label(name);
			ui.add(egui::Slider::new(&mut entry.weight, 0..=100));
			ui.end_row();
		}
	});
	let pool: Vec<&str> = content.rotation.iter().map(|map| map.name.as_str()).collect();
	ui.label(RichText::new(format!("Map pool: {}", pool.join(", "))).weak());

	section(ui, "Sessions");
	ui.checkbox(&mut settings.breaks, "Take breaks: the game closes after a few matches and comes back later");

	section(ui, "Shown on Discord");
	ui.label(RichText::new("The Valorant Tracker app's own Discord options.").weak());
	ui.checkbox(&mut settings.show_mode, "Current Playlist");
	ui.checkbox(&mut settings.show_party, "Party Size");
	ui.checkbox(&mut settings.show_score, "Match Score");
	ui.checkbox(&mut settings.show_rank, "Current Rank");
	ui.checkbox(&mut settings.show_agent, "Current Agent");
}

pub fn marvel(ui: &mut egui::Ui, settings: &mut crate::marvel::Settings) {
	use crate::marvel::TEAM_MAX;

	section(ui, "Team");
	ui.label(RichText::new("Alone the card says Idle; in a team it says In Team with the size and an Ask to Join button.").weak());
	ui.horizontal(|ui| {
		ui.label("Team size from");
		ui.add(egui::DragValue::new(&mut settings.team_min).range(1..=TEAM_MAX));
		ui.label("to");
		ui.add(egui::DragValue::new(&mut settings.team_max).range(settings.team_min..=TEAM_MAX));
	});
	settings.team_max = settings.team_max.max(settings.team_min);
	ui.label(RichText::new("Set both to 1 to stay Idle.").weak());

	section(ui, "Small image");
	egui::Grid::new("marvel-small").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
		field(ui, "Image", &mut settings.small_image, "https://... (a hero portrait)");
		field(ui, "Hover", &mut settings.small_text, "shown on hover");
	});

	section(ui, "Sessions");
	ui.checkbox(&mut settings.breaks, "Take breaks: the game closes after a while and comes back later");
}
