use serde::{Deserialize, Serialize};

use crate::{
	discord::{Activity, Button, Kind},
	valorant,
};

/// The Discord application custom profiles use when they leave the ID blank.
/// Any application works, because the title comes from `CustomPresence::title`.
pub const DEFAULT_CLIENT_ID: &str = valorant::data::TRACKER_CLIENT_ID;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Timer {
	#[default]
	None,
	/// Counts up from when the profile started.
	Elapsed,
	/// Counts down `minutes` from when the profile started, then repeats.
	Countdown { minutes: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomPresence {
	/// Blank uses `DEFAULT_CLIENT_ID`.
	pub client_id: String,
	pub kind: Kind,
	/// The bold title. Blank shows the Discord application's own name.
	pub title: String,
	pub details: String,
	pub state: String,
	pub timer: Timer,
	pub large_image: String,
	pub large_text: String,
	pub small_image: String,
	pub small_text: String,
	pub party: Option<[u32; 2]>,
	pub buttons: Vec<Button>,
}

impl Default for CustomPresence {
	fn default() -> Self {
		CustomPresence {
			client_id: String::new(),
			kind: Kind::Playing,
			title: "My Presence".into(),
			details: "Doing something".into(),
			state: String::new(),
			timer: Timer::Elapsed,
			large_image: String::new(),
			large_text: String::new(),
			small_image: String::new(),
			small_text: String::new(),
			party: None,
			buttons: Vec::new(),
		}
	}
}

fn text(value: &str) -> Option<String> {
	let value = value.trim();
	(!value.is_empty()).then(|| value.to_owned())
}

impl CustomPresence {
	pub fn client_id(&self) -> &str {
		text(&self.client_id).map_or(DEFAULT_CLIENT_ID, |_| self.client_id.trim())
	}

	/// The activity at `now` for a profile that started at `started` (Unix ms).
	pub fn activity(&self, started: u64, now: u64) -> Activity {
		let (start, end) = match self.timer {
			Timer::None => (None, None),
			Timer::Elapsed => (Some(started), None),
			Timer::Countdown { minutes } => {
				let length = minutes.max(1) as u64 * 60_000;
				let cycle_start = started + (now.saturating_sub(started) / length) * length;
				(None, Some(cycle_start + length))
			}
		};
		Activity {
			kind: self.kind,
			name: text(&self.title),
			details: text(&self.details),
			state: text(&self.state),
			start,
			end,
			large_image: text(&self.large_image),
			large_text: text(&self.large_text),
			small_image: text(&self.small_image),
			small_text: text(&self.small_text),
			party: self.party,
			party_id: None,
			join_secret: None,
			buttons: self.buttons.clone(),
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
	Custom(CustomPresence),
	Valorant(valorant::Settings),
	MarvelRivals(crate::marvel::Settings),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
	pub id: u64,
	pub name: String,
	pub source: Source,
}

impl Profile {
	pub fn client_id(&self) -> &str {
		match &self.source {
			Source::Custom(custom) => custom.client_id(),
			Source::Valorant(_) => valorant::data::TRACKER_CLIENT_ID,
			Source::MarvelRivals(_) => crate::marvel::CLIENT_ID,
		}
	}
}

/// The templates offered by "New from template".
pub fn templates() -> Vec<(&'static str, Source)> {
	vec![
		("Valorant Tracker App", Source::Valorant(valorant::Settings::default())),
		("Marvel Rivals", Source::MarvelRivals(crate::marvel::Settings::default())),
		("Custom", Source::Custom(CustomPresence::default())),
	]
}
