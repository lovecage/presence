//! What the OS does for the app: one running copy, and hiding or showing the
//! window from outside the UI loop (the tray, a second launch).

#[cfg(windows)]
mod imp {
	use std::{ffi::OsStr, iter, os::windows::ffi::OsStrExt};

	use windows_sys::Win32::{
		Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND},
		System::Threading::{CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject},
		UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow},
	};

	const MUTEX_NAME: &str = r"Local\presence-single-instance";
	const SHOW_EVENT_NAME: &str = r"Local\presence-show-window";

	fn wide(text: &str) -> Vec<u16> {
		OsStr::new(text).encode_wide().chain(iter::once(0)).collect()
	}

	/// Claims the single-instance lock. If another copy holds it, asks that copy
	/// to show its window and returns false.
	pub fn claim_single_instance() -> bool {
		unsafe {
			// The handle lives as long as the process; Windows releases it on exit.
			CreateMutexW(std::ptr::null(), 0, wide(MUTEX_NAME).as_ptr());
			if GetLastError() != ERROR_ALREADY_EXISTS {
				return true;
			}
			let event = OpenEventW(EVENT_MODIFY_STATE, 0, wide(SHOW_EVENT_NAME).as_ptr());
			if !event.is_null() {
				SetEvent(event);
			}
			false
		}
	}

	/// Calls `on_show` on a background thread each time a second launch asks to be shown.
	pub fn on_show_request(on_show: impl Fn() + Send + 'static) {
		let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT_NAME).as_ptr()) };
		if event.is_null() {
			return;
		}
		let event = event as usize;
		std::thread::spawn(move || {
			loop {
				unsafe { WaitForSingleObject(event as HANDLE, INFINITE) };
				on_show();
			}
		});
	}

	pub fn show_window(hwnd: isize) {
		let hwnd = hwnd as HWND;
		unsafe {
			ShowWindow(hwnd, SW_SHOW);
			if IsIconic(hwnd) != 0 {
				ShowWindow(hwnd, SW_RESTORE);
			}
			SetForegroundWindow(hwnd);
		}
	}

	pub fn hide_window(hwnd: isize) {
		unsafe { ShowWindow(hwnd as HWND, SW_HIDE) };
	}

	/// Shown and not minimized.
	pub fn is_window_visible(hwnd: isize) -> bool {
		let hwnd = hwnd as HWND;
		unsafe { IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 }
	}
}

#[cfg(not(windows))]
mod imp {
	pub fn claim_single_instance() -> bool {
		true
	}
	pub fn on_show_request(_on_show: impl Fn() + Send + 'static) {}
	pub fn show_window(_hwnd: isize) {}
	pub fn hide_window(_hwnd: isize) {}
	pub fn is_window_visible(_hwnd: isize) -> bool {
		true
	}
}

pub use imp::*;
