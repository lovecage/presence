pub mod content;
pub mod data;
pub mod sim;

use serde::{Deserialize, Serialize};

pub use sim::Sim;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeWeight {
	pub id: String,
	pub weight: u32,
}

/// The Valorant Tracker template's settings. The `show_*` switches are the
/// Tracker app's own Discord settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
	/// Agents picked from at random each match; empty means any agent.
	pub agents: Vec<String>,
	/// Party size, re-rolled within this range between matches.
	pub party_min: u8,
	pub party_max: u8,
	pub tier: u8,
	pub rr: u8,
	/// Competitive wins and losses move `tier` and `rr`.
	pub rank_moves: bool,
	pub modes: Vec<ModeWeight>,
	/// Sessions end: the game closes and the presence shows "Reviewing Stats" until the next session.
	pub breaks: bool,
	pub show_agent: bool,
	pub show_party: bool,
	pub show_mode: bool,
	pub show_score: bool,
	pub show_rank: bool,
}

impl Default for Settings {
	fn default() -> Self {
		let weights = [("competitive", 40), ("unrated", 15), ("swiftplay", 30), ("spikerush", 5), ("deathmatch", 7), ("team-deathmatch", 3)];
		Settings {
			agents: vec!["Hush".into()],
			party_min: 1,
			party_max: 1,
			tier: 9,
			rr: 50,
			rank_moves: true,
			modes: weights.iter().map(|(id, weight)| ModeWeight { id: (*id).into(), weight: *weight }).collect(),
			breaks: true,
			show_agent: true,
			show_party: true,
			show_mode: true,
			show_score: true,
			show_rank: true,
		}
	}
}
