//! The saved state: profiles and settings in `config.json` under the user's
//! config folder (`%APPDATA%\presence` on Windows).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::profile::{Profile, Source};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
	/// Closing the window hides it to the tray instead of quitting.
	pub close_to_tray: bool,
	/// The Discord account to show the presence on; `None` uses the first client found.
	pub discord_user: Option<String>,
}

impl Default for Settings {
	fn default() -> Self {
		Settings { close_to_tray: true, discord_user: None }
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
	pub profiles: Vec<Profile>,
	pub selected: Option<u64>,
	/// The profile shown on Discord; restored on the next launch.
	pub running: Option<u64>,
	pub settings: Settings,
}

impl Default for Config {
	fn default() -> Self {
		let (name, source) = crate::profile::templates().remove(0);
		Config { profiles: vec![Profile { id: 1, name: name.into(), source }], selected: Some(1), running: None, settings: Settings::default() }
	}
}

pub fn dir() -> PathBuf {
	#[cfg(windows)]
	let base = std::env::var_os("APPDATA").map(PathBuf::from);
	#[cfg(target_os = "macos")]
	let base = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"));
	#[cfg(all(unix, not(target_os = "macos")))]
	let base =
		std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
	base.unwrap_or_else(|| PathBuf::from(".")).join("presence")
}

fn path() -> PathBuf {
	dir().join("config.json")
}

impl Config {
	/// Loads the saved config. A missing file gives the default; an unreadable one
	/// is kept aside as `config.json.bad` so a fresh start never overwrites it.
	pub fn load() -> Self {
		let path = path();
		let Ok(bytes) = std::fs::read(&path) else { return Config::default() };
		match serde_json::from_slice(&bytes) {
			Ok(config) => config,
			Err(_) => {
				let _ = std::fs::rename(&path, path.with_extension("json.bad"));
				Config::default()
			}
		}
	}

	/// Writes to a temporary file and renames it over the old one, so a crash
	/// mid-write never leaves a half-written config.
	pub fn save(&self) -> std::io::Result<()> {
		let path = path();
		std::fs::create_dir_all(dir())?;
		let temp = path.with_extension("json.tmp");
		std::fs::write(&temp, serde_json::to_vec_pretty(self).expect("config always serializes"))?;
		std::fs::rename(temp, path)
	}

	pub fn profile(&self, id: u64) -> Option<&Profile> {
		self.profiles.iter().find(|profile| profile.id == id)
	}

	pub fn profile_mut(&mut self, id: u64) -> Option<&mut Profile> {
		self.profiles.iter_mut().find(|profile| profile.id == id)
	}

	pub fn add(&mut self, name: &str, source: Source) -> u64 {
		let id = self.profiles.iter().map(|profile| profile.id).max().unwrap_or(0) + 1;
		self.profiles.push(Profile { id, name: name.into(), source });
		id
	}
}
