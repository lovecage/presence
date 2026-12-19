//! The Marvel Rivals template: the presence the game itself sends through
//! Discord's Social SDK (NetEase's `NtUniSdkDiscordSlayer.dll`), played out
//! over a session of menu time and team play.
//!
//! Seen on Discord: the title "Marvel Rivals" (the app's name), the app icon as
//! the large image, details "Super Hero TPS 6v6", and the state "Idle" alone or
//! "In Team" with the party size and an Ask to Join button. The timer counts
//! from when the state began. Discord adds "Get on Steam" itself, from the
//! app's Steam listing.

use rand::{RngExt, SeedableRng, rngs::StdRng};
use serde::{Deserialize, Serialize};

use crate::discord::Activity;

pub const CLIENT_ID: &str = "1314395942253756416";
pub const APP_NAME: &str = "Marvel Rivals";
/// The application's icon, which Discord shows as the large image.
pub const APP_ICON: &str = "https://cdn.discordapp.com/app-icons/1314395942253756416/2dd7882b887306ab5afad03452869ad8.png?size=256";
pub const DETAILS: &str = "Super Hero TPS 6v6";
pub const TEAM_MAX: u8 = 6;

const SEC: u64 = 1000;
const MIN: u64 = 60 * SEC;
/// After a gap this long (the PC slept), the session restarts.
const MAX_CATCH_UP: u64 = 60 * MIN;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
	/// Team size while in a team, re-rolled within this range. 1 never joins a team.
	pub team_min: u8,
	pub team_max: u8,
	/// The small round image, such as a hero portrait URL, and its hover text.
	pub small_image: String,
	pub small_text: String,
	/// Sessions end: the game closes, and the presence clears until the next session.
	pub breaks: bool,
}

impl Default for Settings {
	fn default() -> Self {
		Settings { team_min: 1, team_max: 6, small_image: String::new(), small_text: String::new(), breaks: true }
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
	Closed,
	Idle,
	InTeam { size: u8, party: String },
}

pub struct Sim {
	settings: Settings,
	rng: StdRng,
	phase: Phase,
	/// When the current phase ends, in Unix ms.
	until: u64,
	/// When the current state began; the card's timer counts from here.
	since: u64,
	/// When the session's game closes.
	session_end: u64,
}

impl Sim {
	pub fn new(settings: Settings, seed: u64, now: u64) -> Self {
		let mut sim = Sim { settings, rng: StdRng::seed_from_u64(seed), phase: Phase::Closed, until: now, since: now, session_end: now };
		sim.open_session(now);
		sim
	}

	pub fn update_settings(&mut self, settings: Settings) {
		self.settings = settings;
	}

	pub fn next_change(&self) -> u64 {
		self.until
	}

	fn wants_team(&self) -> bool {
		self.settings.team_max.min(TEAM_MAX) > 1
	}

	fn team_size(&mut self) -> u8 {
		let low = self.settings.team_min.clamp(1, TEAM_MAX);
		let high = self.settings.team_max.clamp(low, TEAM_MAX);
		self.rng.random_range(low..=high)
	}

	fn open_session(&mut self, at: u64) {
		self.session_end = if self.settings.breaks { at + self.rng.random_range(45 * MIN..4 * 60 * MIN) } else { u64::MAX };
		self.enter_idle(at);
	}

	fn enter_idle(&mut self, at: u64) {
		self.phase = Phase::Idle;
		self.since = at;
		let stay = if self.wants_team() { self.rng.random_range(MIN..20 * MIN) } else { 60 * MIN };
		self.until = (at + stay).min(self.session_end);
	}

	fn enter_team(&mut self, at: u64) {
		let size = self.team_size();
		let party = format!("{:016x}", self.rng.random::<u64>());
		self.phase = Phase::InTeam { size, party };
		self.since = at;
		self.until = (at + self.rng.random_range(5 * MIN..20 * MIN)).min(self.session_end);
	}

	pub fn advance(&mut self, now: u64) {
		if now > self.until + MAX_CATCH_UP {
			self.open_session(now);
		}
		while now >= self.until {
			let at = self.until;
			self.step(at);
		}
	}

	fn step(&mut self, at: u64) {
		if !matches!(self.phase, Phase::Closed) && at >= self.session_end {
			self.phase = Phase::Closed;
			self.until = at + self.rng.random_range(30 * MIN..5 * 60 * MIN);
			return;
		}
		match self.phase.clone() {
			Phase::Closed => self.open_session(at),
			Phase::Idle if self.wants_team() => self.enter_team(at),
			Phase::Idle => self.enter_idle(at),
			Phase::InTeam { size, party } => {
				let roll: f64 = self.rng.random();
				if roll < 0.25 {
					self.enter_idle(at);
				} else if roll < 0.45 {
					// Someone joins or leaves; the team and its timer carry on.
					let size = self.team_size();
					self.phase = Phase::InTeam { size, party };
					self.until = (at + self.rng.random_range(5 * MIN..20 * MIN)).min(self.session_end);
				} else {
					self.phase = Phase::InTeam { size, party };
					self.until = (at + self.rng.random_range(5 * MIN..20 * MIN)).min(self.session_end);
				}
			}
		}
	}

	pub fn activity(&self) -> Option<Activity> {
		let text = |value: &str| (!value.trim().is_empty()).then(|| value.trim().to_owned());
		let mut activity = Activity {
			details: Some(DETAILS.into()),
			start: Some(self.since),
			small_image: text(&self.settings.small_image),
			small_text: text(&self.settings.small_text),
			..Activity::default()
		};
		match &self.phase {
			Phase::Closed => return None,
			Phase::Idle => activity.state = Some("Idle".into()),
			Phase::InTeam { size, party } => {
				activity.state = Some("In Team".into());
				activity.party = Some([*size as u32, TEAM_MAX as u32]);
				activity.party_id = Some(party.clone());
				activity.join_secret = Some(format!("{party}-join"));
			}
		}
		Some(activity)
	}

	pub fn describe(&self) -> String {
		match &self.phase {
			Phase::Closed => "Game closed".into(),
			Phase::Idle => "Idle in the menu".into(),
			Phase::InTeam { size, .. } => format!("In a team of {size}"),
		}
	}
}

/// A sample card for the editor's preview.
pub fn preview(settings: &Settings, now: u64) -> Option<Activity> {
	let mut sim = Sim::new(Settings { breaks: false, ..settings.clone() }, 3, now);
	if sim.wants_team() {
		sim.enter_team(now - 11 * SEC);
	}
	sim.activity()
}

#[cfg(test)]
mod tests {
	use super::*;

	const START: u64 = 1_800_000_000_000;

	#[test]
	fn states_match_the_game() {
		let mut sim = Sim::new(Settings::default(), 1, START);
		let (mut idle, mut team, mut closed) = (0, 0, 0);
		for _ in 0..2000 {
			let at = sim.until;
			sim.advance(at);
			match sim.activity() {
				None => closed += 1,
				Some(activity) => {
					assert_eq!(activity.details.as_deref(), Some(DETAILS));
					assert_eq!(activity.start, Some(sim.since));
					match activity.state.as_deref() {
						Some("Idle") => {
							idle += 1;
							assert!(activity.party.is_none() && activity.join_secret.is_none());
						}
						Some("In Team") => {
							team += 1;
							let [size, max] = activity.party.unwrap();
							assert!((1..=6).contains(&size) && max == 6);
							assert!(activity.join_secret.is_some());
						}
						other => panic!("unexpected state {other:?}"),
					}
				}
			}
		}
		assert!(idle > 0 && team > 0 && closed > 0);
	}

	#[test]
	fn a_solo_player_never_joins_a_team() {
		let settings = Settings { team_min: 1, team_max: 1, ..Settings::default() };
		let mut sim = Sim::new(settings, 2, START);
		for _ in 0..500 {
			let at = sim.until;
			sim.advance(at);
			assert_ne!(sim.activity().and_then(|activity| activity.state), Some("In Team".into()));
		}
	}
}
