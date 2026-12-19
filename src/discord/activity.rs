use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The verb Discord shows above the card ("Playing", "Listening to", ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Kind {
	#[default]
	Playing,
	Listening,
	Watching,
	Competing,
}

impl Kind {
	pub const ALL: [Kind; 4] = [Kind::Playing, Kind::Listening, Kind::Watching, Kind::Competing];

	fn code(self) -> u8 {
		match self {
			Kind::Playing => 0,
			Kind::Listening => 2,
			Kind::Watching => 3,
			Kind::Competing => 5,
		}
	}

	pub fn label(self) -> &'static str {
		match self {
			Kind::Playing => "Playing",
			Kind::Listening => "Listening to",
			Kind::Watching => "Watching",
			Kind::Competing => "Competing in",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Button {
	pub label: String,
	pub url: String,
}

/// One rich presence as Discord shows it. Times are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Activity {
	pub kind: Kind,
	/// Replaces the application's name as the title, where Discord honours it.
	pub name: Option<String>,
	pub details: Option<String>,
	pub state: Option<String>,
	pub start: Option<u64>,
	pub end: Option<u64>,
	pub large_image: Option<String>,
	pub large_text: Option<String>,
	pub small_image: Option<String>,
	pub small_text: Option<String>,
	/// `[current, max]`, which Discord appends to the state as "(1 of 5)".
	pub party: Option<[u32; 2]>,
	/// Groups members of one party; a fixed id is used when this is `None`.
	pub party_id: Option<String>,
	/// With a party, makes Discord show "Ask to Join". Discord shows either this or `buttons`.
	pub join_secret: Option<String>,
	pub buttons: Vec<Button>,
}

fn put(map: &mut Map<String, Value>, key: &str, value: &Option<String>) {
	if let Some(text) = value.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
		map.insert(key.into(), text.into());
	}
}

impl Activity {
	/// The `activity` argument of `SET_ACTIVITY`.
	pub fn to_json(&self) -> Value {
		let mut activity = Map::new();
		activity.insert("type".into(), self.kind.code().into());
		put(&mut activity, "name", &self.name);
		put(&mut activity, "details", &self.details);
		put(&mut activity, "state", &self.state);

		let mut timestamps = Map::new();
		if let Some(start) = self.start {
			timestamps.insert("start".into(), start.into());
		}
		if let Some(end) = self.end {
			timestamps.insert("end".into(), end.into());
		}
		if !timestamps.is_empty() {
			activity.insert("timestamps".into(), timestamps.into());
		}

		let mut assets = Map::new();
		put(&mut assets, "large_image", &self.large_image);
		put(&mut assets, "large_text", &self.large_text);
		put(&mut assets, "small_image", &self.small_image);
		put(&mut assets, "small_text", &self.small_text);
		if !assets.is_empty() {
			activity.insert("assets".into(), assets.into());
		}

		if let Some(size) = self.party {
			let id = self.party_id.as_deref().unwrap_or("presence-party");
			activity.insert("party".into(), json!({ "id": id, "size": size }));
		}
		if let Some(secret) = &self.join_secret {
			activity.insert("secrets".into(), json!({ "join": secret }));
		}

		let buttons: Vec<Value> = self
			.buttons
			.iter()
			.filter(|button| !button.label.trim().is_empty() && !button.url.trim().is_empty())
			.take(2)
			.map(|button| json!({ "label": button.label.trim(), "url": button.url.trim() }))
			.collect();
		if !buttons.is_empty() {
			activity.insert("buttons".into(), buttons.into());
		}
		activity.into()
	}
}
