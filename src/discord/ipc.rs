//! Discord's local IPC: a pipe per running client, framed as
//! `opcode: u32 LE, length: u32 LE, JSON body`.

use std::io::{self, Read, Write};

use serde_json::{Value, json};

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

/// Discord refuses frames above this size; a reply larger than this means a
/// desynced stream, not a real message.
const MAX_FRAME: u32 = 64 * 1024;

#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(unix)]
type Pipe = std::os::unix::net::UnixStream;

pub struct Connection {
	pipe: Pipe,
	nonce: u64,
	/// The pipe number, which tells running Discord clients apart.
	pub index: u8,
	/// The Discord account signed in on that client.
	pub user: DiscordUser,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscordUser {
	pub id: String,
	pub username: String,
	pub global_name: Option<String>,
}

#[derive(Debug)]
pub enum Error {
	Io(io::Error),
	/// No Discord client is listening on any of the ten pipes.
	NotRunning,
	/// Discord rejected a command; the connection stays usable. The text is its reason.
	Discord(String),
	/// Discord closed the connection; the text is its reason.
	Closed(String),
	Protocol(&'static str),
}

impl From<io::Error> for Error {
	fn from(err: io::Error) -> Self {
		Error::Io(err)
	}
}

impl std::fmt::Display for Error {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Error::Io(err) => write!(f, "pipe error: {err}"),
			Error::NotRunning => write!(f, "Discord is not running"),
			Error::Discord(reason) => write!(f, "Discord: {reason}"),
			Error::Closed(reason) => write!(f, "Discord closed the connection: {reason}"),
			Error::Protocol(what) => write!(f, "protocol error: {what}"),
		}
	}
}

#[cfg(windows)]
fn open_pipe(index: u8) -> io::Result<Pipe> {
	std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{index}"))
}

#[cfg(unix)]
fn open_pipe(index: u8) -> io::Result<Pipe> {
	let dir = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().find_map(|key| std::env::var(key).ok()).unwrap_or_else(|| "/tmp".into());
	Pipe::connect(format!("{dir}/discord-ipc-{index}"))
}

impl Connection {
	/// Connects to the Discord client signed in as `user_id`, or to the first one
	/// that accepts the handshake when `user_id` is `None` or that account isn't running.
	pub fn open(client_id: &str, user_id: Option<&str>) -> Result<Self, Error> {
		let mut last = Error::NotRunning;
		let mut first = None;
		for index in 0..10 {
			match Self::open_index(client_id, index) {
				Ok(conn) if user_id.is_none_or(|id| conn.user.id == id) => return Ok(conn),
				Ok(conn) => {
					if first.is_none() {
						first = Some(conn);
					} else {
						conn.close();
					}
				}
				Err(Error::Io(_)) => {}
				Err(err) => last = err,
			}
		}
		first.ok_or(last)
	}

	/// Every Discord client running on this PC, with its signed-in account.
	pub fn list_clients(client_id: &str) -> Vec<(u8, DiscordUser)> {
		(0..10)
			.filter_map(|index| Self::open_index(client_id, index).ok())
			.map(|conn| {
				let entry = (conn.index, conn.user.clone());
				conn.close();
				entry
			})
			.collect()
	}

	fn open_index(client_id: &str, index: u8) -> Result<Self, Error> {
		let pipe = open_pipe(index)?;
		let mut conn = Connection { pipe, nonce: 0, index, user: DiscordUser::default() };
		conn.write_frame(OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id }))?;
		let ready = conn.read_reply()?;
		if ready.get("evt").and_then(Value::as_str) != Some("READY") {
			return Err(Error::Protocol("handshake reply was not READY"));
		}
		let user = &ready["data"]["user"];
		conn.user = DiscordUser {
			id: user["id"].as_str().unwrap_or_default().to_owned(),
			username: user["username"].as_str().unwrap_or_default().to_owned(),
			global_name: user["global_name"].as_str().map(str::to_owned),
		};
		Ok(conn)
	}

	/// Sets the activity, or clears it with `None`, and returns the activity as
	/// Discord stored it. Discord answers every command; an `ERROR` answer carries its reason.
	pub fn set_activity(&mut self, activity: Option<&Value>) -> Result<Value, Error> {
		self.nonce += 1;
		let command = json!({
			"cmd": "SET_ACTIVITY",
			"args": { "pid": std::process::id(), "activity": activity },
			"nonce": self.nonce.to_string(),
		});
		self.write_frame(OP_FRAME, &command)?;
		let mut reply = self.read_reply()?;
		if reply.get("evt").and_then(Value::as_str) == Some("ERROR") {
			let message = reply["data"]["message"].as_str().unwrap_or("unknown error");
			return Err(Error::Discord(message.to_owned()));
		}
		Ok(reply["data"].take())
	}

	/// Whether the pipe is still open, checked without reading from it.
	#[cfg(windows)]
	pub fn is_alive(&self) -> bool {
		use std::os::windows::io::AsRawHandle;
		let mut available = 0u32;
		let handle = self.pipe.as_raw_handle();
		unsafe {
			windows_sys::Win32::System::Pipes::PeekNamedPipe(
				handle,
				std::ptr::null_mut(),
				0,
				std::ptr::null_mut(),
				&mut available,
				std::ptr::null_mut(),
			) != 0
		}
	}

	#[cfg(unix)]
	pub fn is_alive(&self) -> bool {
		true
	}

	pub fn close(mut self) {
		let _ = self.write_frame(OP_CLOSE, &json!({}));
	}

	fn write_frame(&mut self, opcode: u32, body: &Value) -> Result<(), Error> {
		let body = serde_json::to_vec(body).expect("JSON values always serialize");
		let mut frame = Vec::with_capacity(8 + body.len());
		frame.extend_from_slice(&opcode.to_le_bytes());
		frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
		frame.extend_from_slice(&body);
		self.pipe.write_all(&frame)?;
		Ok(())
	}

	/// Reads frames until a command reply arrives, answering pings on the way.
	fn read_reply(&mut self) -> Result<Value, Error> {
		loop {
			let mut header = [0u8; 8];
			self.pipe.read_exact(&mut header)?;
			let opcode = u32::from_le_bytes(header[0..4].try_into().unwrap());
			let length = u32::from_le_bytes(header[4..8].try_into().unwrap());
			if length > MAX_FRAME {
				return Err(Error::Protocol("frame too large"));
			}
			let mut body = vec![0u8; length as usize];
			self.pipe.read_exact(&mut body)?;
			let value: Value = serde_json::from_slice(&body).map_err(|_| Error::Protocol("frame is not JSON"))?;
			match opcode {
				OP_FRAME => return Ok(value),
				OP_PING => self.write_frame(OP_PONG, &value)?,
				OP_CLOSE => {
					let message = value["message"].as_str().unwrap_or("no reason given");
					return Err(Error::Closed(message.to_owned()));
				}
				_ => {}
			}
		}
	}
}
