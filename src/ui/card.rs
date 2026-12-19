//! A copy of the Discord profile's activity card, so an edit can be checked
//! without opening Discord.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2, vec2};

use crate::discord::Activity;

const CARD: Color32 = Color32::from_rgb(0x1e, 0x1f, 0x22);
const TITLE: Color32 = Color32::from_rgb(0xf2, 0xf3, 0xf5);
const TEXT: Color32 = Color32::from_rgb(0xdb, 0xde, 0xe1);
const MUTED: Color32 = Color32::from_rgb(0xb5, 0xba, 0xc1);
const TIMER: Color32 = Color32::from_rgb(0x23, 0xa5, 0x5a);
const BUTTON: Color32 = Color32::from_rgb(0x3a, 0x3b, 0x41);
const PLACEHOLDER: Color32 = Color32::from_rgb(0x2b, 0x2d, 0x31);

const LARGE: f32 = 96.0;
const SMALL: f32 = 32.0;

/// "6:16", or "1:02:09" past an hour, as Discord writes elapsed and remaining time.
pub fn clock(millis: u64) -> String {
	let total = millis / 1000;
	let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
	if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

fn is_url(source: &str) -> bool {
	source.starts_with("https://") || source.starts_with("http://")
}

/// Discord's small game controller icon in front of the timer.
fn controller(ui: &mut egui::Ui) {
	let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
	let body = Rect::from_center_size(rect.center(), vec2(14.0, 9.0));
	ui.painter().rect_filled(body, 4.0, TIMER);
	let left = body.left_center() + vec2(4.0, 0.0);
	ui.painter().line_segment([left - vec2(2.0, 0.0), left + vec2(2.0, 0.0)], Stroke::new(1.4, CARD));
	ui.painter().line_segment([left - vec2(0.0, 2.0), left + vec2(0.0, 2.0)], Stroke::new(1.4, CARD));
	ui.painter().circle_filled(body.right_center() - vec2(4.0, 0.0), 1.4, CARD);
}

/// Draws an image source (a URL, or an uploaded asset key that can't be previewed) into `rect`.
fn image(ui: &mut egui::Ui, rect: Rect, source: &str, rounding: f32, hover: Option<&str>) {
	let response = if is_url(source) {
		ui.put(rect, egui::Image::new(source.to_owned()).fit_to_exact_size(rect.size()).corner_radius(rounding))
	} else {
		ui.painter().rect_filled(rect, rounding, PLACEHOLDER);
		ui.painter().text(rect.center(), Align2::CENTER_CENTER, source, FontId::proportional(10.0), MUTED);
		ui.allocate_rect(rect, Sense::hover())
	};
	if let Some(text) = hover.filter(|text| !text.is_empty()) {
		response.on_hover_text(text);
	}
}

/// The card for `activity`, titled with the application's name unless the activity names itself.
/// `app_icon` stands in for the large image when the activity sets none, as Discord does.
pub fn show(ui: &mut egui::Ui, activity: Option<&Activity>, app_name: &str, app_icon: Option<&str>, now: u64) {
	egui::Frame::new().fill(CARD).corner_radius(CornerRadius::same(8)).inner_margin(12).show(ui, |ui| {
		ui.set_width(360.0);
		let Some(activity) = activity else {
			ui.label(RichText::new("Nothing showing").color(MUTED));
			return;
		};
		ui.label(RichText::new(activity.kind.label()).size(12.0).strong().color(TEXT));
		ui.add_space(6.0);
		ui.horizontal_top(|ui| {
			let large = activity.large_image.as_deref().or(app_icon);
			if let Some(large) = large {
				let (rect, _) = ui.allocate_exact_size(Vec2::splat(LARGE), Sense::hover());
				image(ui, rect, large, 8.0, activity.large_text.as_deref());
				if let Some(small) = activity.small_image.as_deref() {
					let center = rect.max - Vec2::splat(SMALL / 2.0 - 4.0);
					ui.painter().circle_filled(center, SMALL / 2.0 + 3.0, CARD);
					let small_rect = Rect::from_center_size(center, Vec2::splat(SMALL));
					image(ui, small_rect, small, SMALL / 2.0, activity.small_text.as_deref());
				}
				ui.add_space(6.0);
			}
			ui.vertical(|ui| {
				ui.spacing_mut().item_spacing.y = 2.0;
				let title = activity.name.as_deref().unwrap_or(app_name);
				ui.label(RichText::new(title).size(15.0).strong().color(TITLE));
				if let Some(details) = &activity.details {
					ui.label(RichText::new(details).size(13.0).color(TEXT));
				}
				let mut state = activity.state.clone().unwrap_or_default();
				if let Some([current, max]) = activity.party {
					state = format!("{state} ({current} of {max})").trim().to_owned();
				}
				if !state.is_empty() {
					ui.label(RichText::new(state).size(13.0).color(TEXT));
				}
				let timer = match (activity.start, activity.end) {
					(_, Some(end)) => Some(format!("{} left", clock(end.saturating_sub(now)))),
					(Some(start), None) => Some(clock(now.saturating_sub(start))),
					(None, None) => None,
				};
				if let Some(timer) = timer {
					ui.horizontal(|ui| {
						ui.spacing_mut().item_spacing.x = 4.0;
						controller(ui);
						ui.label(RichText::new(timer).size(13.0).strong().color(TIMER));
					});
				}
			});
		});
		if activity.join_secret.is_some() && activity.party.is_some() {
			ui.add_space(8.0);
			let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
			ui.painter().rect(rect, 4.0, BUTTON, Stroke::NONE, egui::StrokeKind::Inside);
			ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Ask to Join", FontId::proportional(14.0), TITLE);
		}
		for button in activity.buttons.iter().filter(|button| !button.label.trim().is_empty()).take(2) {
			ui.add_space(8.0);
			let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
			let fill = if response.hovered() { BUTTON.gamma_multiply(1.3) } else { BUTTON };
			ui.painter().rect(rect, 4.0, fill, Stroke::NONE, egui::StrokeKind::Inside);
			ui.painter().text(rect.center(), Align2::CENTER_CENTER, button.label.trim(), FontId::proportional(14.0), TITLE);
			response.on_hover_text(&button.url);
		}
	});
}
