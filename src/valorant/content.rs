//! The map pool and agent list, which change during the year. A bundled copy
//! ships in the binary; a newer copy is fetched from the repo's
//! `data/valorant.json` and cached, so a new rotation needs no app update.

use std::{
	sync::{Arc, OnceLock, RwLock},
	time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};

use super::data::{self, MapSet};

pub const REMOTE_URL: &str = "https://raw.githubusercontent.com/lovecage/presence/master/data/valorant.json";
/// The cached copy is refetched once it is older than this.
const REFRESH_AFTER: Duration = Duration::from_secs(12 * 60 * 60);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapInfo {
	pub id: String,
	pub name: String,
	pub image: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
	/// The Competitive rotation, shared by Unrated, Swiftplay, Spike Rush and Deathmatch.
	pub rotation: Vec<MapInfo>,
	pub team_deathmatch: Vec<MapInfo>,
	pub agents: Vec<String>,
}

impl Content {
	pub fn bundled() -> Self {
		let info = |map: &data::Map| MapInfo { id: map.id.into(), name: map.name.into(), image: map.image.into() };
		Content {
			rotation: data::BUNDLED_ROTATION.iter().filter_map(|id| data::map(id)).map(info).collect(),
			team_deathmatch: data::MAPS.iter().filter(|map| map.set == MapSet::TeamDeathmatch).map(info).collect(),
			agents: data::BUNDLED_AGENTS.iter().map(|name| (*name).into()).collect(),
		}
	}

	pub fn maps(&self, set: MapSet) -> &[MapInfo] {
		match set {
			MapSet::Rotation => &self.rotation,
			MapSet::TeamDeathmatch => &self.team_deathmatch,
		}
	}

	/// A fetched copy is used only if every list has entries.
	fn is_usable(&self) -> bool {
		!self.rotation.is_empty() && !self.team_deathmatch.is_empty() && !self.agents.is_empty()
	}
}

fn slot() -> &'static RwLock<Arc<Content>> {
	static CONTENT: OnceLock<RwLock<Arc<Content>>> = OnceLock::new();
	CONTENT.get_or_init(|| RwLock::new(Arc::new(Content::bundled())))
}

pub fn current() -> Arc<Content> {
	slot().read().unwrap().clone()
}

fn install(content: Content) {
	if content.is_usable() {
		*slot().write().unwrap() = Arc::new(content);
	}
}

/// Loads the cached copy, then refreshes it from the repo in the background
/// when it is missing or stale. Failures keep whatever copy is loaded.
pub fn load(cache_path: std::path::PathBuf) {
	let cached = std::fs::read(&cache_path).ok().and_then(|bytes| serde_json::from_slice::<Content>(&bytes).ok());
	let fresh = std::fs::metadata(&cache_path)
		.and_then(|meta| meta.modified())
		.ok()
		.and_then(|modified| SystemTime::now().duration_since(modified).ok())
		.is_some_and(|age| age < REFRESH_AFTER);
	if let Some(content) = cached {
		install(content);
	}
	if fresh {
		return;
	}
	std::thread::spawn(move || {
		let Ok(mut response) = ureq::get(REMOTE_URL).call() else { return };
		let Ok(body) = response.body_mut().read_to_vec() else { return };
		let Ok(content) = serde_json::from_slice::<Content>(&body) else { return };
		if content.is_usable() {
			let _ = std::fs::write(&cache_path, &body);
			install(content);
		}
	});
}
