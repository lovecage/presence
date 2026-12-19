//! Valorant content as the Valorant Tracker Overwolf app (v1.32.16) names and
//! draws it: mode names, map art URLs, rank tiers and icons.
//!
//! The map pool and agent list change during the year, so they have a bundled
//! copy here and a newer one in `data/valorant.json`, which `content.rs` fetches.

pub const TRACKER_CLIENT_ID: &str = "1347234435434811525";
pub const APP_ICON: &str = "https://trackercdn.com/cdn/tracker.gg/valorant/ow-app-icon.png";
pub const APP_TEXT: &str = "Valorant Tracker";
pub const RANK_ICON_BASE: &str = "https://trackercdn.com/cdn/tracker.gg/valorant/icons/tiersv2";
pub const BUTTON_LABEL: &str = "Get Valorant Tracker";
pub const BUTTON_URL: &str = "https://go.tracker.gg/valorant-ow-app-discord-presence";
pub const PARTY_MAX: u8 = 5;
/// The party size Valorant refuses for Competitive.
pub const RANKED_BLOCKED_PARTY: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scoring {
	/// First to `win` rounds. `overtime` is the score both teams must reach
	/// before overtime starts, after which a team must lead by two.
	Rounds { win: u32, overtime: Option<u32> },
	/// First to `target` kills (one player, or the team in TDM), or the most
	/// kills when `limit_secs` runs out. The card shows the player's kills - deaths.
	Kills { target: u32, limit_secs: u32, team: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapSet {
	/// The Competitive rotation, which Unrated, Swiftplay and Spike Rush share.
	Rotation,
	/// The Team Deathmatch maps.
	TeamDeathmatch,
}

#[derive(Debug)]
pub struct Mode {
	pub id: &'static str,
	pub name: &'static str,
	pub scoring: Scoring,
	pub maps: MapSet,
	/// Seconds in the queue, before the rank adds its own wait.
	pub queue_secs: (u32, u32),
	pub agent_select_secs: (u32, u32),
	/// Seconds per round, buy phase and round end included.
	pub round_secs: (f64, f64),
	pub ranked: bool,
}

pub const MODES: &[Mode] = &[
	Mode {
		id: "competitive",
		name: "Competitive",
		scoring: Scoring::Rounds { win: 13, overtime: Some(12) },
		maps: MapSet::Rotation,
		queue_secs: (60, 240),
		agent_select_secs: (75, 95),
		round_secs: (108.0, 22.0),
		ranked: true,
	},
	Mode {
		id: "unrated",
		name: "Unrated",
		scoring: Scoring::Rounds { win: 13, overtime: None },
		maps: MapSet::Rotation,
		queue_secs: (40, 150),
		agent_select_secs: (60, 90),
		round_secs: (104.0, 22.0),
		ranked: false,
	},
	Mode {
		id: "swiftplay",
		name: "Swiftplay",
		scoring: Scoring::Rounds { win: 5, overtime: None },
		maps: MapSet::Rotation,
		queue_secs: (30, 120),
		agent_select_secs: (50, 75),
		round_secs: (94.0, 18.0),
		ranked: false,
	},
	Mode {
		id: "spikerush",
		name: "Spike Rush",
		scoring: Scoring::Rounds { win: 4, overtime: None },
		maps: MapSet::Rotation,
		queue_secs: (30, 100),
		agent_select_secs: (40, 60),
		round_secs: (78.0, 16.0),
		ranked: false,
	},
	Mode {
		id: "deathmatch",
		name: "Deathmatch",
		scoring: Scoring::Kills { target: 40, limit_secs: 540, team: false },
		maps: MapSet::Rotation,
		queue_secs: (20, 70),
		agent_select_secs: (10, 20),
		round_secs: (0.0, 0.0),
		ranked: false,
	},
	Mode {
		id: "team-deathmatch",
		name: "Team Deathmatch",
		scoring: Scoring::Kills { target: 100, limit_secs: 570, team: true },
		maps: MapSet::TeamDeathmatch,
		queue_secs: (30, 90),
		agent_select_secs: (40, 60),
		round_secs: (0.0, 0.0),
		ranked: false,
	},
];

pub fn mode(id: &str) -> Option<&'static Mode> {
	MODES.iter().find(|mode| mode.id == id)
}

pub struct Map {
	pub id: &'static str,
	pub name: &'static str,
	pub image: &'static str,
	pub set: MapSet,
}

pub const MAPS: &[Map] = &[
	Map { id: "abyss", name: "Abyss", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/9.0/abyss.jpg", set: MapSet::Rotation },
	Map { id: "ascent", name: "Ascent", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/ascent.jpg", set: MapSet::Rotation },
	Map { id: "bind", name: "Bind", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/bind.jpg", set: MapSet::Rotation },
	Map { id: "breeze", name: "Breeze", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/breeze.jpg", set: MapSet::Rotation },
	Map {
		id: "corrode",
		name: "Corrode",
		image: "https://titles.trackercdn.com/valorant-api/maps/1c18ab1f-420d-0d8b-71d0-77ad3c439115/splash.png",
		set: MapSet::Rotation,
	},
	Map {
		id: "fracture",
		name: "Fracture",
		image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/fracture.jpg",
		set: MapSet::Rotation,
	},
	Map { id: "haven", name: "Haven", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/haven.jpg", set: MapSet::Rotation },
	Map { id: "icebox", name: "Icebox", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/icebox.jpg", set: MapSet::Rotation },
	Map { id: "lotus", name: "Lotus", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/lotus.jpg", set: MapSet::Rotation },
	Map { id: "pearl", name: "Pearl", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/pearl.jpg", set: MapSet::Rotation },
	Map { id: "split", name: "Split", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/split.jpg", set: MapSet::Rotation },
	Map { id: "sunset", name: "Sunset", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/sunset.jpg", set: MapSet::Rotation },
	Map {
		id: "summit",
		name: "Summit",
		image: "https://titles.trackercdn.com/valorant-api/maps/756da597-416b-c0f2-f47b-afbdf28670bc/splash.png",
		set: MapSet::Rotation,
	},
	Map {
		id: "district",
		name: "District",
		image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/district.jpg",
		set: MapSet::TeamDeathmatch,
	},
	Map { id: "drift", name: "Drift", image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/drift.jpg", set: MapSet::TeamDeathmatch },
	Map {
		id: "glitch",
		name: "Glitch",
		image: "https://titles.trackercdn.com/valorant-api/maps/d6336a5a-428f-c591-98db-c8a291159134/splash.png",
		set: MapSet::TeamDeathmatch,
	},
	Map {
		id: "kasbah",
		name: "Kasbah",
		image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/kasbah.jpg",
		set: MapSet::TeamDeathmatch,
	},
	Map {
		id: "piazza",
		name: "Piazza",
		image: "https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/7.04/piazza.jpg",
		set: MapSet::TeamDeathmatch,
	},
];

pub fn map(id: &str) -> Option<&'static Map> {
	MAPS.iter().find(|map| map.id == id)
}

/// The Competitive rotation for Season 2026 Act 6 (patch 13.08 onwards).
pub const BUNDLED_ROTATION: &[&str] = &["abyss", "bind", "corrode", "haven", "lotus", "sunset", "summit"];

pub const BUNDLED_AGENTS: &[&str] = &[
	"Astra",
	"Breach",
	"Brimstone",
	"Chamber",
	"Clove",
	"Cypher",
	"Deadlock",
	"Fade",
	"Gekko",
	"Harbor",
	"Hush",
	"Iso",
	"Jett",
	"KAY/O",
	"Killjoy",
	"Miks",
	"Neon",
	"Omen",
	"Phoenix",
	"Raze",
	"Reyna",
	"Sage",
	"Skye",
	"Sova",
	"Tejo",
	"Veto",
	"Viper",
	"Vyse",
	"Waylay",
	"Yoru",
];

/// Tier ids as the rank icon URLs number them. 1 and 2 are unused.
pub const RANKS: &[(u8, &str)] = &[
	(0, "Unrated"),
	(3, "Iron 1"),
	(4, "Iron 2"),
	(5, "Iron 3"),
	(6, "Bronze 1"),
	(7, "Bronze 2"),
	(8, "Bronze 3"),
	(9, "Silver 1"),
	(10, "Silver 2"),
	(11, "Silver 3"),
	(12, "Gold 1"),
	(13, "Gold 2"),
	(14, "Gold 3"),
	(15, "Platinum 1"),
	(16, "Platinum 2"),
	(17, "Platinum 3"),
	(18, "Diamond 1"),
	(19, "Diamond 2"),
	(20, "Diamond 3"),
	(21, "Ascendant 1"),
	(22, "Ascendant 2"),
	(23, "Ascendant 3"),
	(24, "Immortal 1"),
	(25, "Immortal 2"),
	(26, "Immortal 3"),
	(27, "Radiant"),
];

pub const LOWEST_TIER: u8 = 3;
pub const HIGHEST_TIER: u8 = 27;

pub fn rank_name(tier: u8) -> &'static str {
	RANKS.iter().find(|(id, _)| *id == tier).map_or("Unrated", |(_, name)| name)
}

pub fn rank_icon(tier: u8) -> String {
	format!("{RANK_ICON_BASE}/{tier}.png")
}
