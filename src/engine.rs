//! The presence engine: one thread that owns the Discord connection, works out
//! what the running profile shows right now, and sends it when it changes.
//! It runs apart from the window, so a hidden window never delays an update.

use std::{
	collections::VecDeque,
	sync::{
		Arc, Mutex,
		mpsc::{self, RecvTimeoutError},
	},
	thread::JoinHandle,
	time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::{
	discord::{
		Activity,
		ipc::{Connection, Error},
	},
	profile::{Profile, Source},
	valorant::Sim,
};

/// Discord allows about five activity updates per 20 seconds; later ones wait
/// for a slot, and only the newest state is sent.
const RATE_WINDOW: Duration = Duration::from_secs(20);
const RATE_LIMIT: usize = 5;
/// How often an idle connection is checked, so a restarted Discord gets the presence back.
const HEALTH_CHECK: Duration = Duration::from_secs(15);
const RETRY_MIN: Duration = Duration::from_secs(3);
const RETRY_MAX: Duration = Duration::from_secs(60);

pub fn now_ms() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

// Sent a few times a minute at most, so the variant size gap costs nothing.
#[allow(clippy::large_enum_variant)]
pub enum Command {
	/// Shows this profile, or applies its edits if it is already showing.
	Run(Profile),
	Stop,
	/// The Discord account to show the presence on.
	SetUser(Option<String>),
	/// Clears the presence and ends the thread.
	Quit,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Link {
	#[default]
	Idle,
	Connecting,
	Connected {
		user: String,
	},
	/// Not connected; retrying. The text says why.
	Retrying(String),
}

#[derive(Debug, Clone, Default)]
pub struct Status {
	pub link: Link,
	pub running: Option<u64>,
	/// What Discord was last given.
	pub shown: Option<Activity>,
	/// What the Valorant simulation is doing, for the UI.
	pub scene: Option<String>,
	/// The last error Discord returned for an update, cleared by the next success.
	pub error: Option<String>,
}

pub enum Event {
	StatusChanged,
	/// The Valorant simulation's rank moved; the profile should save it.
	RankChanged {
		profile: u64,
		tier: u8,
		rr: u8,
	},
}

// Sent a few times a minute at most, so the variant size gap costs nothing.
#[allow(clippy::large_enum_variant)]
enum Driver {
	Custom { profile: Profile, started: u64 },
	Valorant { profile: Profile, sim: Sim },
	Marvel { profile: Profile, sim: crate::marvel::Sim },
}

impl Driver {
	fn new(profile: Profile, now: u64) -> Self {
		match &profile.source {
			Source::Custom(_) => Driver::Custom { profile, started: now },
			Source::Valorant(settings) => {
				let sim = Sim::new(settings.clone(), now ^ 0x9e37_79b9_7f4a_7c15, now);
				Driver::Valorant { profile, sim }
			}
			Source::MarvelRivals(settings) => {
				let sim = crate::marvel::Sim::new(settings.clone(), now ^ 0x9e37_79b9_7f4a_7c15, now);
				Driver::Marvel { profile, sim }
			}
		}
	}

	fn profile(&self) -> &Profile {
		match self {
			Driver::Custom { profile, .. } | Driver::Valorant { profile, .. } | Driver::Marvel { profile, .. } => profile,
		}
	}

	/// Applies an edited profile in place, keeping its timer and simulation running.
	fn update(&mut self, edited: Profile) -> bool {
		match (self, &edited.source) {
			(Driver::Custom { profile, .. }, Source::Custom(_)) if profile.id == edited.id => *profile = edited,
			(Driver::Valorant { profile, sim }, Source::Valorant(settings)) if profile.id == edited.id => {
				sim.update_settings(settings.clone());
				*profile = edited;
			}
			(Driver::Marvel { profile, sim }, Source::MarvelRivals(settings)) if profile.id == edited.id => {
				sim.update_settings(settings.clone());
				*profile = edited;
			}
			_ => return false,
		}
		true
	}

	/// The activity at `now`, and when it next changes.
	fn tick(&mut self, now: u64) -> (Option<Activity>, Option<u64>) {
		match self {
			Driver::Custom { profile, started } => {
				let Source::Custom(custom) = &profile.source else { unreachable!() };
				let activity = custom.activity(*started, now);
				let next = activity.end.filter(|_| matches!(custom.timer, crate::profile::Timer::Countdown { .. }));
				(Some(activity), next)
			}
			Driver::Valorant { sim, .. } => {
				sim.advance(now);
				(sim.activity(), Some(sim.next_change()))
			}
			Driver::Marvel { sim, .. } => {
				sim.advance(now);
				(sim.activity(), Some(sim.next_change()))
			}
		}
	}
}

pub struct Engine {
	commands: mpsc::Sender<Command>,
	pub status: Arc<Mutex<Status>>,
	thread: Option<JoinHandle<()>>,
}

impl Engine {
	pub fn start(user: Option<String>, notify: impl Fn(Event) + Send + 'static) -> Self {
		let (commands, inbox) = mpsc::channel();
		let status = Arc::new(Mutex::new(Status::default()));
		let shared = status.clone();
		let thread = std::thread::Builder::new()
			.name("presence-engine".into())
			.spawn(move || Worker::new(inbox, shared, Box::new(notify), user).run())
			.expect("spawn engine thread");
		Engine { commands, status, thread: Some(thread) }
	}

	pub fn send(&self, command: Command) {
		let _ = self.commands.send(command);
	}

	/// Tells the thread to clear the presence and end, and hands back its handle
	/// so the caller can wait for it after releasing any lock the thread may need.
	pub fn stop_thread(&mut self) -> Option<JoinHandle<()>> {
		let _ = self.commands.send(Command::Quit);
		self.thread.take()
	}
}

struct Worker {
	inbox: mpsc::Receiver<Command>,
	status: Arc<Mutex<Status>>,
	notify: Box<dyn Fn(Event) + Send>,
	user: Option<String>,
	driver: Option<Driver>,
	conn: Option<Connection>,
	/// What Discord holds now; `None` when unknown (fresh connection).
	sent: Option<Option<Activity>>,
	sends: VecDeque<Instant>,
	retry_at: Option<Instant>,
	retry_delay: Duration,
	checked_at: Instant,
	rank: Option<(u8, u8)>,
}

impl Worker {
	fn new(inbox: mpsc::Receiver<Command>, status: Arc<Mutex<Status>>, notify: Box<dyn Fn(Event) + Send>, user: Option<String>) -> Self {
		Worker {
			inbox,
			status,
			notify,
			user,
			driver: None,
			conn: None,
			sent: None,
			sends: VecDeque::new(),
			retry_at: None,
			retry_delay: RETRY_MIN,
			checked_at: Instant::now(),
			rank: None,
		}
	}

	fn set_status(&self, change: impl FnOnce(&mut Status)) {
		let mut status = self.status.lock().unwrap();
		let before = format!("{status:?}");
		change(&mut status);
		let changed = before != format!("{status:?}");
		drop(status);
		if changed {
			(self.notify)(Event::StatusChanged);
		}
	}

	fn disconnect(&mut self) {
		if let Some(conn) = self.conn.take() {
			conn.close();
		}
		self.sent = None;
	}

	fn handle(&mut self, command: Command) -> bool {
		match command {
			Command::Run(profile) => {
				let same_client = self.driver.as_ref().is_some_and(|driver| driver.profile().client_id() == profile.client_id());
				let updated = self.driver.as_mut().is_some_and(|driver| driver.update(profile.clone()));
				if !updated {
					self.rank = None;
					self.driver = Some(Driver::new(profile.clone(), now_ms()));
				}
				if !same_client {
					self.disconnect();
					self.retry_at = None;
				}
				self.set_status(|status| status.running = Some(profile.id));
			}
			Command::Stop => {
				self.driver = None;
				self.set_status(|status| {
					status.running = None;
					status.scene = None;
				});
			}
			Command::SetUser(user) => {
				if self.user != user {
					self.user = user;
					self.disconnect();
					self.retry_at = None;
				}
			}
			Command::Quit => {
				if let Some(conn) = self.conn.as_mut() {
					let _ = conn.set_activity(None);
				}
				self.disconnect();
				return false;
			}
		}
		true
	}

	fn run(mut self) {
		loop {
			let deadline = self.work();
			let wait = deadline.map_or(Duration::from_secs(3600), |at| at.saturating_duration_since(Instant::now()));
			match self.inbox.recv_timeout(wait) {
				Ok(command) => {
					if !self.handle(command) {
						return;
					}
					// Apply every queued command before talking to Discord.
					while let Ok(command) = self.inbox.try_recv() {
						if !self.handle(command) {
							return;
						}
					}
				}
				Err(RecvTimeoutError::Timeout) => {}
				Err(RecvTimeoutError::Disconnected) => return,
			}
		}
	}

	/// Brings Discord up to date and returns when to look again.
	fn work(&mut self) -> Option<Instant> {
		let now = now_ms();
		let Some(driver) = self.driver.as_mut() else {
			if let Some(conn) = self.conn.as_mut() {
				let _ = conn.set_activity(None);
			}
			self.disconnect();
			self.set_status(|status| {
				status.link = Link::Idle;
				status.shown = None;
				status.error = None;
			});
			return None;
		};
		let (desired, next_change) = driver.tick(now);
		let client_id = driver.profile().client_id().to_owned();
		let profile_id = driver.profile().id;
		let scene = match driver {
			Driver::Valorant { sim, .. } => {
				let rank = sim.rank();
				if self.rank.is_some_and(|last| last != rank) {
					(self.notify)(Event::RankChanged { profile: profile_id, tier: rank.0, rr: rank.1 });
				}
				self.rank = Some(rank);
				Some(sim.describe())
			}
			Driver::Marvel { sim, .. } => Some(sim.describe()),
			Driver::Custom { .. } => None,
		};
		self.set_status(|status| status.scene = scene);

		let mut wake = next_change.map(|at| Instant::now() + Duration::from_millis(at.saturating_sub(now)));
		let mut soonest = |at: Instant| wake = Some(wake.map_or(at, |current| current.min(at)));

		if self.conn.is_some() && self.checked_at.elapsed() >= HEALTH_CHECK {
			self.checked_at = Instant::now();
			if !self.conn.as_ref().is_some_and(Connection::is_alive) {
				self.disconnect();
			}
		}

		if self.conn.is_none() {
			if self.retry_at.is_some_and(|at| Instant::now() < at) {
				soonest(self.retry_at.unwrap());
				return wake;
			}
			self.set_status(|status| status.link = Link::Connecting);
			match Connection::open(&client_id, self.user.as_deref()) {
				Ok(conn) => {
					let user = conn.user.global_name.clone().unwrap_or_else(|| conn.user.username.clone());
					self.conn = Some(conn);
					self.sent = None;
					self.retry_at = None;
					self.retry_delay = RETRY_MIN;
					self.checked_at = Instant::now();
					self.set_status(|status| status.link = Link::Connected { user });
				}
				Err(err) => {
					let at = Instant::now() + self.retry_delay;
					self.retry_at = Some(at);
					self.retry_delay = (self.retry_delay * 2).min(RETRY_MAX);
					self.set_status(|status| status.link = Link::Retrying(err.to_string()));
					soonest(at);
					return wake;
				}
			}
		}

		if self.sent.as_ref() != Some(&desired) {
			while self.sends.front().is_some_and(|at| at.elapsed() >= RATE_WINDOW) {
				self.sends.pop_front();
			}
			if self.sends.len() >= RATE_LIMIT {
				soonest(self.sends[0] + RATE_WINDOW);
				return wake;
			}
			let conn = self.conn.as_mut().expect("connected above");
			let json = desired.as_ref().map(Activity::to_json);
			self.sends.push_back(Instant::now());
			match conn.set_activity(json.as_ref()) {
				Ok(_) => {
					self.sent = Some(desired.clone());
					self.set_status(|status| {
						status.shown = desired;
						status.error = None;
					});
				}
				Err(Error::Discord(message)) => {
					// Discord refused this activity; keep the connection and wait for an edit.
					self.sent = Some(desired);
					self.set_status(|status| status.error = Some(message));
				}
				Err(err) => {
					self.disconnect();
					self.set_status(|status| status.link = Link::Retrying(err.to_string()));
					soonest(Instant::now() + RETRY_MIN);
					return wake;
				}
			}
		}
		soonest(self.checked_at + HEALTH_CHECK);
		wake
	}
}
