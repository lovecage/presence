//! A Valorant session played out in time: menus, queues, agent select and
//! matches with round-by-round scores, then breaks. `activity` renders the
//! current moment exactly as the Valorant Tracker app writes its presence.

use rand::{RngExt, SeedableRng, rngs::StdRng};

use super::{
	Settings,
	content::{self, Content, MapInfo},
	data::{self, Mode, Scoring},
};
use crate::discord::{Activity, Button};

const SEC: u64 = 1000;
const MIN: u64 = 60 * SEC;
/// After a gap this long (the PC slept), the session restarts instead of
/// replaying every match it missed.
const MAX_CATCH_UP: u64 = 60 * MIN;

#[derive(Debug, Clone)]
struct Pick {
	mode: &'static Mode,
	map: MapInfo,
	agent: String,
}

#[derive(Debug, Clone)]
struct Match {
	pick: Pick,
	started: u64,
	wins: u32,
	losses: u32,
	kills: u32,
	deaths: u32,
	/// The chance this team wins a round, before momentum.
	strength: f64,
	/// Whether the player's side took the last round.
	last_won: Option<bool>,
	/// Kill modes end at this time (someone reached the target, or time ran out).
	end_at: u64,
	kill_rate: f64,
	death_rate: f64,
}

#[derive(Debug, Clone)]
enum Phase {
	/// A break: the game is closed and Tracker stays open in the background.
	Reviewing,
	Menu,
	Queue(Pick),
	AgentSelect(Pick),
	Loading(Pick),
	InMatch(Match),
}

/// How a finished match ended, for the UI and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchResult {
	pub mode: &'static str,
	pub wins: u32,
	pub losses: u32,
	pub kills: u32,
	pub deaths: u32,
	/// Match length in ms.
	pub length: u64,
}

pub struct Sim {
	settings: Settings,
	rng: StdRng,
	phase: Phase,
	/// When the current phase ends, in Unix ms.
	until: u64,
	/// Tracker's session timer: set when it opens and again when a match ends.
	timer: u64,
	party: u8,
	tier: u8,
	rr: i32,
	matches_left: u32,
	pub last_match: Option<MatchResult>,
}

fn normal(rng: &mut StdRng, mean: f64, sd: f64) -> f64 {
	let u1: f64 = rng.random_range(f64::EPSILON..1.0);
	let u2: f64 = rng.random();
	mean + sd * (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

fn secs(rng: &mut StdRng, (low, high): (u32, u32)) -> u64 {
	rng.random_range(low as u64 * SEC..=high as u64 * SEC)
}

impl Sim {
	pub fn new(settings: Settings, seed: u64, now: u64) -> Self {
		let tier = settings.tier;
		let rr = settings.rr as i32;
		let mut sim = Sim {
			settings,
			rng: StdRng::seed_from_u64(seed),
			phase: Phase::Menu,
			until: now,
			timer: now,
			party: 1,
			tier,
			rr,
			matches_left: 0,
			last_match: None,
		};
		sim.open_session(now);
		// Join partway through the opening menu so a restart doesn't look like a fresh launch every time.
		sim.until = now + sim.rng.random_range(10 * SEC..90 * SEC);
		sim
	}

	/// Applies changed settings without restarting the session. A changed rank
	/// replaces the simulated one.
	pub fn update_settings(&mut self, settings: Settings) {
		if settings.tier != self.settings.tier || settings.rr != self.settings.rr {
			self.tier = settings.tier;
			self.rr = settings.rr as i32;
		}
		self.party = self.party.clamp(settings.party_min.max(1), settings.party_max.max(settings.party_min).max(1));
		self.settings = settings;
	}

	/// The simulated rank, which drifts from the settings as Competitive matches finish.
	pub fn rank(&self) -> (u8, u8) {
		(self.tier, self.rr.clamp(0, 99) as u8)
	}

	pub fn next_change(&self) -> u64 {
		self.until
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

	fn roll_party(&mut self) {
		let low = self.settings.party_min.clamp(1, data::PARTY_MAX);
		let high = self.settings.party_max.clamp(low, data::PARTY_MAX);
		self.party = self.rng.random_range(low..=high);
	}

	fn open_session(&mut self, at: u64) {
		self.timer = at;
		self.matches_left = if self.settings.breaks { self.rng.random_range(1..=6) } else { u32::MAX };
		self.roll_party();
		self.phase = Phase::Menu;
		self.until = at + self.rng.random_range(40 * SEC..150 * SEC);
	}

	fn lobby_time(&mut self) -> u64 {
		let roll: f64 = self.rng.random();
		if roll < 0.70 {
			self.rng.random_range(20 * SEC..150 * SEC)
		} else if roll < 0.92 {
			self.rng.random_range(150 * SEC..8 * MIN)
		} else {
			self.rng.random_range(8 * MIN..25 * MIN)
		}
	}

	fn pick(&mut self, content: &Content) -> Option<Pick> {
		// Valorant doesn't let a party of four queue Competitive.
		let allowed = |mode: &Mode| !(mode.ranked && self.party == data::RANKED_BLOCKED_PARTY);
		let weighted: Vec<(&'static Mode, u32)> = self
			.settings
			.modes
			.iter()
			.filter_map(|entry| Some((data::mode(&entry.id)?, entry.weight)))
			.filter(|(mode, weight)| *weight > 0 && allowed(mode))
			.collect();
		let total: u32 = weighted.iter().map(|(_, weight)| weight).sum();
		let mode = if total == 0 {
			// Nothing allowed is weighted (Competitive only, as a party of four): play Unrated.
			data::mode(if self.settings.modes.iter().any(|entry| entry.weight > 0) { "unrated" } else { "swiftplay" })?
		} else {
			let mut roll = self.rng.random_range(0..total);
			weighted
				.iter()
				.find(|(_, weight)| {
					roll < *weight || {
						roll -= weight;
						false
					}
				})
				.map(|(mode, _)| *mode)?
		};
		let maps = content.maps(mode.maps);
		let map = maps.get(self.rng.random_range(0..maps.len().max(1)))?.clone();
		let pool: Vec<&String> =
			if self.settings.agents.is_empty() { content.agents.iter().collect() } else { self.settings.agents.iter().collect() };
		let agent = pool.get(self.rng.random_range(0..pool.len().max(1))).map_or_else(|| "Unknown Agent".into(), |name| (*name).clone());
		Some(Pick { mode, map, agent })
	}

	fn rank_wait(&mut self) -> u64 {
		// Higher ranks wait longer for a match.
		let above_gold = self.tier.saturating_sub(14) as u64;
		self.rng.random_range(0..=above_gold * 10 * SEC)
	}

	fn step(&mut self, at: u64) {
		let phase = std::mem::replace(&mut self.phase, Phase::Menu);
		match phase {
			Phase::Reviewing => {
				// The game relaunches while Tracker is still open, so its timer carries on.
				let timer = self.timer;
				self.open_session(at);
				self.timer = timer;
			}
			Phase::Menu if self.matches_left == 0 => {
				// The game closes and Tracker stays open, showing "Reviewing Stats" with
				// the timer still counting from the last match. Most breaks are long.
				self.phase = Phase::Reviewing;
				let mut length =
					if self.rng.random_bool(0.6) { self.rng.random_range(MIN..15 * MIN) } else { self.rng.random_range(15 * MIN..2 * 60 * MIN) };
				if self.rng.random_bool(0.75) {
					length += self.rng.random_range(30 * MIN..5 * 60 * MIN);
				}
				self.until = at + length;
			}
			Phase::Menu => match self.pick(&content::current()) {
				Some(pick) => {
					let mut wait = secs(&mut self.rng, pick.mode.queue_secs);
					if pick.mode.ranked {
						wait += self.rank_wait();
					}
					self.phase = Phase::Queue(pick);
					self.until = at + wait;
				}
				None => {
					self.phase = Phase::Menu;
					self.until = at + MIN;
				}
			},
			Phase::Queue(pick) => {
				self.until = at + secs(&mut self.rng, pick.mode.agent_select_secs);
				self.phase = Phase::AgentSelect(pick);
			}
			Phase::AgentSelect(pick) => {
				let dodge = matches!(pick.mode.scoring, Scoring::Rounds { win: 13, .. }) && self.rng.random_bool(0.03);
				if dodge {
					self.phase = Phase::Menu;
					self.until = at + self.rng.random_range(30 * SEC..90 * SEC);
				} else {
					self.phase = Phase::Loading(pick);
					self.until = at + self.rng.random_range(15 * SEC..35 * SEC);
				}
			}
			Phase::Loading(pick) => self.start_match(pick, at),
			Phase::InMatch(mut game) => {
				if self.play(&mut game, at) {
					self.finish_match(&game, at);
				} else {
					self.phase = Phase::InMatch(game);
				}
			}
		}
	}

	fn start_match(&mut self, pick: Pick, at: u64) {
		let strength = normal(&mut self.rng, 0.5, 0.07).clamp(0.3, 0.7);
		let (end_at, kill_rate, death_rate) = match pick.mode.scoring {
			Scoring::Kills { limit_secs, team: false, .. } => {
				let length = (limit_secs as f64 * self.rng.random_range(0.72..1.0)) as u64 * SEC;
				(at + length, self.rng.random_range(2.5..5.0), self.rng.random_range(3.0..4.5))
			}
			Scoring::Kills { limit_secs, team: true, .. } => {
				let length = (limit_secs as f64 * self.rng.random_range(0.7..1.0)) as u64 * SEC;
				(at + length, self.rng.random_range(2.0..3.6), self.rng.random_range(2.0..3.4))
			}
			Scoring::Rounds { .. } => (0, 0.0, 0.0),
		};
		let mut game = Match { pick, started: at, wins: 0, losses: 0, kills: 0, deaths: 0, strength, last_won: None, end_at, kill_rate, death_rate };
		self.until = self.next_event(&mut game, at);
		self.phase = Phase::InMatch(game);
	}

	fn next_event(&mut self, game: &mut Match, at: u64) -> u64 {
		match game.pick.mode.scoring {
			Scoring::Rounds { .. } => {
				let (mean, sd) = game.pick.mode.round_secs;
				let length = normal(&mut self.rng, mean, sd).clamp(mean * 0.45, mean * 1.6);
				at + (length * SEC as f64) as u64
			}
			Scoring::Kills { .. } => {
				// Kills and deaths arrive as a Poisson stream at the combined per-minute rate.
				let rate = (game.kill_rate + game.death_rate) / MIN as f64;
				let gap = -self.rng.random_range(f64::EPSILON..1.0f64).ln() / rate;
				(at + gap as u64).min(game.end_at)
			}
		}
	}

	/// Plays the event due at `at`. Returns true when the match is over.
	fn play(&mut self, game: &mut Match, at: u64) -> bool {
		match game.pick.mode.scoring {
			Scoring::Rounds { win, overtime } => {
				let momentum = match game.last_won {
					Some(true) => 0.04,
					Some(false) => -0.04,
					None => 0.0,
				};
				let won = self.rng.random_bool((game.strength + momentum).clamp(0.1, 0.9));
				if won {
					game.wins += 1;
				} else {
					game.losses += 1;
				}
				game.last_won = Some(won);
				let over = match overtime {
					Some(at_score) if game.wins >= at_score && game.losses >= at_score => game.wins.abs_diff(game.losses) >= 2,
					_ => game.wins >= win || game.losses >= win,
				};
				if !over {
					self.until = self.next_event(game, at);
				}
				over
			}
			Scoring::Kills { target, team, .. } => {
				if at >= game.end_at {
					return true;
				}
				if self.rng.random_bool(game.kill_rate / (game.kill_rate + game.death_rate)) {
					game.kills += 1;
				} else {
					game.deaths += 1;
				}
				if !team && game.kills >= target {
					return true;
				}
				self.until = self.next_event(game, at);
				false
			}
		}
	}

	fn finish_match(&mut self, game: &Match, at: u64) {
		self.last_match = Some(MatchResult {
			mode: game.pick.mode.id,
			wins: game.wins,
			losses: game.losses,
			kills: game.kills,
			deaths: game.deaths,
			length: at - game.started,
		});
		if game.pick.mode.ranked && self.settings.rank_moves && self.tier >= data::LOWEST_TIER {
			let change = if game.wins > game.losses { self.rng.random_range(14..=26) } else { -self.rng.random_range(14..=26) };
			self.rr += change;
			if self.rr >= 100 && self.tier < data::HIGHEST_TIER {
				self.tier += 1;
				self.rr -= 100;
			} else if self.rr < 0 && self.tier > data::LOWEST_TIER {
				self.tier -= 1;
				self.rr += 100;
			}
			self.rr = self.rr.clamp(0, 99);
		}
		self.matches_left = self.matches_left.saturating_sub(1);
		if self.rng.random_bool(0.15) {
			self.roll_party();
		}
		self.timer = at;
		self.phase = Phase::Menu;
		self.until = at + self.lobby_time();
	}

	/// The presence the Valorant Tracker app would show right now, or `None`
	/// when every option is switched off.
	pub fn activity(&self) -> Option<Activity> {
		let settings = &self.settings;
		// Tracker clears its presence when every option is switched off.
		if !(settings.show_agent || settings.show_party || settings.show_mode || settings.show_score || settings.show_rank) {
			return None;
		}
		let button = Button { label: data::BUTTON_LABEL.into(), url: data::BUTTON_URL.into() };
		let mut activity = Activity {
			start: Some(self.timer),
			large_image: Some(data::APP_ICON.into()),
			large_text: Some(data::APP_TEXT.into()),
			buttons: vec![button],
			..Activity::default()
		};
		let prefix = |pick: &Pick| if settings.show_mode { format!("{}: ", pick.mode.name) } else { String::new() };

		let (details, agent) = match &self.phase {
			Phase::Reviewing => {
				activity.details = Some("Reviewing Stats".into());
				return Some(activity);
			}
			Phase::Menu => ("In Main Menu".to_owned(), None),
			Phase::Queue(pick) => (format!("{}In Queue", prefix(pick)), None),
			Phase::AgentSelect(pick) => (format!("{}Agent Select", prefix(pick)), None),
			Phase::Loading(pick) => (format!("{}Loading Screen", prefix(pick)), Some(&pick.agent)),
			Phase::InMatch(game) => {
				let mode = if settings.show_mode { game.pick.mode.name } else { "In Match" };
				let details = if !settings.show_score {
					mode.to_owned()
				} else if matches!(game.pick.mode.scoring, Scoring::Rounds { .. }) {
					format!("{mode}: {} - {}", game.wins, game.losses)
				} else {
					format!("{mode}: {} - {}", game.kills, game.deaths)
				};
				activity.start = Some(game.started);
				activity.large_image = Some(game.pick.map.image.clone());
				activity.large_text = Some(game.pick.map.name.clone());
				(details, Some(&game.pick.agent))
			}
		};
		activity.details = Some(details);

		let mut state = String::new();
		if let Some(agent) = agent.filter(|_| settings.show_agent) {
			state = format!("{agent} | ");
		}
		if settings.show_party {
			state.push_str(&format!("Party {}/{}", self.party, data::PARTY_MAX));
		}
		activity.state = (!state.is_empty()).then_some(state);

		// Tracker skips rank 0 (Unrated): its id is falsy in their check.
		if settings.show_rank && self.tier != 0 {
			activity.small_image = Some(data::rank_icon(self.tier));
			activity.small_text = Some(data::rank_name(self.tier).into());
		} else if matches!(self.phase, Phase::InMatch(_)) {
			activity.small_image = Some(data::APP_ICON.into());
			activity.small_text = Some(data::APP_TEXT.into());
		}
		Some(activity)
	}

	/// A short label for the UI, such as "Competitive on Bind, 7 - 5".
	pub fn describe(&self) -> String {
		match &self.phase {
			Phase::Reviewing => "On a break: game closed, Tracker open".into(),
			Phase::Menu => match &self.last_match {
				Some(last) if last.kills + last.deaths > 0 => format!("In the main menu (last match {} - {})", last.kills, last.deaths),
				Some(last) => {
					let outcome = if last.wins > last.losses { "won" } else { "lost" };
					format!("In the main menu (last match {outcome} {} - {})", last.wins, last.losses)
				}
				None => "In the main menu".into(),
			},
			Phase::Queue(pick) => format!("Queueing {}", pick.mode.name),
			Phase::AgentSelect(pick) => format!("Agent select: {} on {}", pick.agent, pick.map.name),
			Phase::Loading(pick) => format!("Loading {}", pick.map.name),
			Phase::InMatch(game) => format!("{} on {} as {}", game.pick.mode.name, game.pick.map.name, game.pick.agent),
		}
	}
}

/// A sample in-match card for the editor's preview, before the profile is started.
pub fn preview(settings: &Settings, now: u64) -> Option<Activity> {
	let mut sim = Sim::new(Settings { breaks: false, ..settings.clone() }, 7, now);
	for _ in 0..50 {
		if let Phase::InMatch(game) = &mut sim.phase {
			if matches!(game.pick.mode.scoring, Scoring::Rounds { .. }) {
				(game.wins, game.losses) = (3, 1);
			} else {
				(game.kills, game.deaths) = (18, 11);
			}
			game.started = now - 376 * SEC;
			return sim.activity();
		}
		let at = sim.until;
		sim.advance(at);
	}
	sim.activity()
}

#[cfg(test)]
mod tests {
	use super::*;

	const START: u64 = 1_800_000_000_000;

	fn settings_with(modes: &[(&str, u32)]) -> Settings {
		Settings {
			modes: modes.iter().map(|(id, weight)| super::super::ModeWeight { id: (*id).into(), weight: *weight }).collect(),
			..Settings::default()
		}
	}

	/// Mode, wins, losses, kills, deaths, length in ms.
	type Finished = (String, u32, u32, u32, u32, u64);

	/// Steps the sim event by event and records every match's final score and length.
	fn run(settings: Settings, seed: u64, days: u64) -> (Sim, Vec<Finished>) {
		let mut sim = Sim::new(settings, seed, START);
		let mut results = Vec::new();
		let end = START + days * 24 * 60 * MIN;
		while sim.until < end {
			let at = sim.until;
			sim.advance(at);
			if let Some(last) = sim.last_match.take() {
				results.push((last.mode.to_owned(), last.wins, last.losses, last.kills, last.deaths, last.length));
			}
		}
		(sim, results)
	}

	#[test]
	fn competitive_scores_follow_the_rules() {
		let (_, results) = run(settings_with(&[("competitive", 1)]), 1, 30);
		assert!(results.len() > 100, "only {} matches", results.len());
		let mut overtime = 0;
		for (_, wins, losses, ..) in &results {
			let (high, low) = (*wins.max(losses), *wins.min(losses));
			if low >= 12 {
				overtime += 1;
				assert_eq!(high - low, 2, "overtime must end two ahead: {wins} - {losses}");
			} else {
				assert_eq!(high, 13, "regulation ends at 13: {wins} - {losses}");
			}
		}
		assert!(overtime > 0, "no match went to overtime");
	}

	#[test]
	fn first_to_modes_end_at_their_target() {
		for (mode, target) in [("swiftplay", 5), ("spikerush", 4), ("unrated", 13)] {
			let (_, results) = run(settings_with(&[(mode, 1)]), 2, 10);
			assert!(!results.is_empty());
			for (_, wins, losses, ..) in results {
				assert_eq!(wins.max(losses), target, "{mode} ended {wins} - {losses}");
				assert!(wins.min(losses) < target);
			}
		}
	}

	#[test]
	fn match_lengths_are_realistic() {
		let (_, results) = run(Settings::default(), 3, 60);
		let average = |mode: &str| {
			let lengths: Vec<u64> = results.iter().filter(|r| r.0 == mode).map(|r| r.5).collect();
			assert!(!lengths.is_empty(), "no {mode} matches");
			lengths.iter().sum::<u64>() as f64 / lengths.len() as f64 / MIN as f64
		};
		let competitive = average("competitive");
		let swiftplay = average("swiftplay");
		let deathmatch = average("deathmatch");
		assert!((32.0..48.0).contains(&competitive), "competitive averages {competitive:.1} min");
		assert!((10.0..17.0).contains(&swiftplay), "swiftplay averages {swiftplay:.1} min");
		assert!((6.0..9.1).contains(&deathmatch), "deathmatch averages {deathmatch:.1} min");
	}

	#[test]
	fn a_party_of_four_never_queues_competitive() {
		let settings = Settings { party_min: 4, party_max: 4, ..settings_with(&[("competitive", 1), ("swiftplay", 1)]) };
		let (_, results) = run(settings, 9, 10);
		assert!(!results.is_empty());
		assert!(results.iter().all(|r| r.0 != "competitive"));
		let only_competitive = Settings { party_min: 4, party_max: 4, ..settings_with(&[("competitive", 1)]) };
		let (_, results) = run(only_competitive, 10, 5);
		assert!(!results.is_empty() && results.iter().all(|r| r.0 == "unrated"));
	}

	#[test]
	fn deathmatch_stops_at_forty_kills() {
		let (_, results) = run(settings_with(&[("deathmatch", 1)]), 4, 10);
		assert!(results.iter().all(|r| r.3 <= 40));
	}

	#[test]
	fn activity_matches_tracker_format() {
		let mut sim = Sim::new(settings_with(&[("swiftplay", 1)]), 5, START);
		let mut seen_score = false;
		for _ in 0..200 {
			let at = sim.until;
			sim.advance(at);
			let Some(activity) = sim.activity() else { continue };
			assert_eq!(activity.buttons[0].url, data::BUTTON_URL);
			if matches!(sim.phase, Phase::Reviewing) {
				assert_eq!(activity.details.as_deref(), Some("Reviewing Stats"));
				assert_eq!((activity.state, activity.small_image), (None, None));
				continue;
			}
			assert_eq!(activity.small_text.as_deref(), Some("Silver 1"));
			if let Phase::InMatch(game) = &sim.phase {
				seen_score = true;
				assert_eq!(activity.details, Some(format!("Swiftplay: {} - {}", game.wins, game.losses)));
				assert_eq!(activity.state.as_deref(), Some("Hush | Party 1/5"));
				assert_eq!(activity.start, Some(game.started));
				assert!(content::current().rotation.iter().any(|map| Some(&map.name) == activity.large_text.as_ref()));
			} else if matches!(sim.phase, Phase::Menu) {
				assert_eq!(activity.details.as_deref(), Some("In Main Menu"));
				assert_eq!(activity.state.as_deref(), Some("Party 1/5"));
			}
		}
		assert!(seen_score);
	}

	#[test]
	fn breaks_show_reviewing_stats_and_sessions_return() {
		let (sim, results) = run(Settings::default(), 6, 7);
		assert!(results.len() > 20);
		let mut sim = sim;
		let mut breaks = 0;
		for _ in 0..2000 {
			let at = sim.until;
			let timer = sim.timer;
			let was_reviewing = matches!(sim.phase, Phase::Reviewing);
			sim.advance(at);
			let activity = sim.activity().expect("the presence never clears");
			if was_reviewing {
				// The game relaunched with Tracker's timer still running.
				assert!(matches!(sim.phase, Phase::Menu));
				assert_eq!(sim.timer, timer);
			}
			if matches!(sim.phase, Phase::Reviewing) {
				breaks += 1;
				assert_eq!(activity.details.as_deref(), Some("Reviewing Stats"));
			}
		}
		assert!(breaks > 0, "the game never closed");
	}

	#[test]
	fn rank_moves_with_competitive_results() {
		let (sim, _) = run(settings_with(&[("competitive", 1)]), 7, 20);
		assert_ne!(sim.rank(), (9, 50));
		assert!((data::LOWEST_TIER..=data::HIGHEST_TIER).contains(&sim.rank().0));
	}

	#[test]
	fn a_long_sleep_restarts_the_session() {
		let mut sim = Sim::new(Settings::default(), 8, START);
		let later = START + 10 * 60 * MIN;
		sim.advance(later);
		assert!(sim.until > later);
		assert!(sim.timer >= later - MAX_CATCH_UP);
	}
}
