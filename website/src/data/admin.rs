//! Admin dashboard data models, presets, formatters, and chart geometry
//! matching `services/cloud/src/admin` and `website/src/lib/admin.ts`.

use serde::Deserialize;
use serde::Serialize;

use crate::data::plans::format_int;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
	pub visitors: u64,
	pub sessions: u64,
	pub pageviews: u64,
	pub bounce_rate: f64,
	pub average_session_seconds: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Day {
	/// UTC day's first millisecond.
	pub day: i64,
	pub visitors: u64,
	pub pageviews: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Count {
	pub key: String,
	pub count: u64,
	pub visitors: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
	pub from: i64,
	pub to: i64,
	pub summary: Summary,
	pub previous: Summary,
	pub days: Vec<Day>,
	pub pages: Vec<Count>,
	pub sources: Vec<Count>,
	pub devices: Vec<Count>,
	pub browsers: Vec<Count>,
	pub site_events: Vec<Count>,
	pub server_events: Vec<Count>,
	pub truncated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
	pub id: String,
	pub name: String,
	pub plan: String,
	pub included_documents: Option<u64>,
	pub active_documents: u64,
	pub standing: String,
	pub subscription_status: Option<String>,
	pub stripe_customer: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromoCode {
	pub id: String,
	pub code: String,
	pub active: bool,
	pub customer: Option<String>,
	pub times_redeemed: u64,
	pub max_redemptions: Option<u64>,
	pub expires_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Coupon {
	pub id: String,
	pub name: Option<String>,
	pub percent_off: Option<f64>,
	pub amount_off: Option<u64>,
	pub currency: Option<String>,
	pub duration: Option<String>,
	pub duration_in_months: Option<u32>,
	pub valid: bool,
	pub times_redeemed: u64,
	pub created: i64,
	pub visibility: String,
	pub project: Option<String>,
	pub created_by: Option<String>,
	pub codes: Vec<PromoCode>,
}

/// Payload sent to `POST /v1/admin/coupons`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewCoupon {
	pub name: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub percent_off: Option<f64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub amount_off: Option<u64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub currency: Option<String>,
	pub duration: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub duration_in_months: Option<u32>,
	pub visibility: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub code: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub project: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub max_redemptions: Option<u64>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub expires_at: Option<i64>,
}

/// One quick-fill coupon preset shown above the coupon form.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
	pub label: &'static str,
	pub name: &'static str,
	pub percent_off: f64,
	pub duration: &'static str,
	pub duration_in_months: Option<u32>,
	pub visibility: &'static str,
}

/// Standard offers promised on `/pricing`.
pub const PRESETS: &[Preset] = &[
	Preset {
		label: "Free forever",
		name: "Free forever",
		percent_off: 100.0,
		duration: "forever",
		duration_in_months: None,
		visibility: "private",
	},
	Preset {
		label: "Open source",
		name: "Open source: Builder free",
		percent_off: 100.0,
		duration: "forever",
		duration_in_months: None,
		visibility: "private",
	},
	Preset {
		label: "Free trial",
		name: "Free for 3 months",
		percent_off: 100.0,
		duration: "repeating",
		duration_in_months: Some(3),
		visibility: "private",
	},
	Preset {
		label: "Small team",
		name: "Small team: 50% off a year",
		percent_off: 50.0,
		duration: "repeating",
		duration_in_months: Some(12),
		visibility: "private",
	},
	Preset {
		label: "Launch code",
		name: "Launch: 20% off",
		percent_off: 20.0,
		duration: "once",
		duration_in_months: None,
		visibility: "public",
	},
];

/// `1,284` below ten thousand, `12.9K` or `1.2M` above.
pub fn format_count(value: u64) -> String {
	if value < 10_000 {
		return format_int(value);
	}
	if value < 1_000_000 {
		let k = (value as f64) / 1_000.0;
		let rounded = (k * 10.0).round() / 10.0;
		if (rounded.fract()).abs() < f64::EPSILON {
			format!("{}K", rounded as u64)
		} else {
			format!("{rounded:.1}K")
		}
	} else {
		let m = (value as f64) / 1_000_000.0;
		let rounded = (m * 10.0).round() / 10.0;
		if (rounded.fract()).abs() < f64::EPSILON {
			format!("{}M", rounded as u64)
		} else {
			format!("{rounded:.1}M")
		}
	}
}

/// `0.4321` as `"43%"`.
pub fn format_share(value: f64) -> String {
	format!("{}%", (value * 100.0).round() as i64)
}

/// Seconds as `"45s"`, `"3m 05s"`, or `"1h 02m"`.
pub fn format_seconds(seconds: f64) -> String {
	let total = seconds.max(0.0).round() as u64;
	if total < 60 {
		return format!("{total}s");
	}
	let minutes = total / 60;
	if minutes < 60 {
		return format!("{minutes}m {:02}s", total % 60);
	}
	format!("{}h {:02}m", minutes / 60, minutes % 60)
}

/// Period-over-period delta: `"+12%"`, `"−3%"`, `"new"`, or `"no change"`.
pub fn format_change(current: f64, previous: f64) -> String {
	if (current - previous).abs() < f64::EPSILON {
		return "no change".to_owned();
	}
	if previous == 0.0 {
		return "new".to_owned();
	}
	let change = (((current - previous) / previous) * 100.0).round() as i64;
	match change.cmp(&0) {
		std::cmp::Ordering::Equal => "no change".to_owned(),
		std::cmp::Ordering::Greater => format!("+{change}%"),
		std::cmp::Ordering::Less => format!("\u{2212}{}%", change.unsigned_abs()),
	}
}

/// Convert Unix milliseconds to `(year, month 1..=12, day 1..=31)` in UTC
/// using Howard Hinnant's civil-from-days algorithm.
pub fn utc_ymd_from_millis(millis: i64) -> (i64, u32, u32) {
	let days = millis.div_euclid(86_400_000);
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let doe = (z - era * 146_097) as u64;
	let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
	let y = (yoe as i64) + era * 400;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
	let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
	let year = y + i64::from(m <= 2);
	(year, m, d)
}

/// Convert `(year, month 1..=12, day 1..=31)` to days since 1970-01-01 UTC.
pub fn days_from_utc_ymd(year: i64, month: u32, day: u32) -> i64 {
	let y = year - i64::from(month <= 2);
	let era = y.div_euclid(400);
	let yoe = (y - era * 400) as u64;
	let m = u64::from(month);
	let d = u64::from(day);
	let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
	let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
	era * 146_097 + (doe as i64) - 719_468
}

/// Format a UTC day timestamp (ms) as `"Jan 10"`.
pub fn format_day(millis: i64) -> String {
	const MONTHS: [&str; 12] = [
		"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
	];
	let (_, month, day) = utc_ymd_from_millis(millis);
	let label = MONTHS
		.get(month.saturating_sub(1) as usize)
		.copied()
		.unwrap_or("");
	format!("{label} {day}")
}

/// Format an ISO `YYYY-MM-DD` date in en-GB long style (`"9 December 2026"`).
pub fn format_long_date(iso: &str) -> String {
	const MONTHS: [&str; 12] = [
		"January",
		"February",
		"March",
		"April",
		"May",
		"June",
		"July",
		"August",
		"September",
		"October",
		"November",
		"December",
	];
	let mut parts = iso.split('-');
	let (Some(year), Some(month_s), Some(day_s)) = (parts.next(), parts.next(), parts.next())
	else {
		return iso.to_owned();
	};
	let (Ok(month), Ok(day)) = (month_s.parse::<usize>(), day_s.parse::<u32>()) else {
		return iso.to_owned();
	};
	let Some(month_name) = month.checked_sub(1).and_then(|idx| MONTHS.get(idx)) else {
		return iso.to_owned();
	};
	format!("{day} {month_name} {year}")
}

/// An amount in a currency's smallest unit, as `"$29"` or `"€4.50"`.
pub fn format_money(amount_cents: u64, currency: &str) -> String {
	let upper = currency.to_uppercase();
	let prefix = match upper.as_str() {
		"USD" => "$",
		"EUR" => "\u{20ac}",
		"GBP" => "\u{00a3}",
		other => other,
	};
	let major = amount_cents / 100;
	let minor = amount_cents % 100;
	let sep = if prefix.len() == 3 && prefix.is_ascii() {
		" "
	} else {
		""
	};
	if minor == 0 {
		format!("{prefix}{sep}{}", format_int(major))
	} else {
		format!("{prefix}{sep}{}.{minor:02}", format_int(major))
	}
}

/// `"100% off forever"`, `"$10 off once"`, `"50% off for 12 months"`.
pub fn describe_discount(coupon: &Coupon) -> String {
	let off = if let Some(percent) = coupon.percent_off {
		if percent.fract().abs() < f64::EPSILON {
			format!("{}% off", percent as i64)
		} else {
			format!("{percent}% off")
		}
	} else {
		format!(
			"{} off",
			format_money(
				coupon.amount_off.unwrap_or(0),
				coupon.currency.as_deref().unwrap_or("usd"),
			)
		)
	};
	match coupon.duration.as_deref() {
		Some("forever") => format!("{off} forever"),
		Some("repeating") => {
			let months = coupon.duration_in_months.unwrap_or(0);
			let suffix = if months == 1 { "" } else { "s" };
			format!("{off} for {months} month{suffix}")
		}
		_ => format!("{off} once"),
	}
}

/// End of a `YYYY-MM-DD` UTC day in Unix seconds, or `None`.
pub fn end_of_day(date: &str) -> Option<i64> {
	let bytes = date.as_bytes();
	if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
		return None;
	}
	let year: i64 = date[0..4].parse().ok()?;
	let month: u32 = date[5..7].parse().ok()?;
	let day: u32 = date[8..10].parse().ok()?;
	if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
		return None;
	}
	let days = days_from_utc_ymd(year, month, day);
	Some(days * 86_400 + 86_399)
}

/// Smallest round number at or above `value`, for a chart's top tick.
pub fn nice_ceiling(value: u64) -> u64 {
	if value == 0 {
		return 1;
	}
	let v = value as f64;
	let magnitude = 10.0_f64.powf(v.log10().floor());
	for step in [1.0, 2.0, 2.5, 5.0, 10.0] {
		let ceiling = step * magnitude;
		if ceiling >= v {
			return ceiling.round() as u64;
		}
	}
	(10.0 * magnitude).round() as u64
}

/// One column in the daily analytics chart.
#[derive(Clone, Debug)]
pub struct Column {
	pub x: f64,
	pub y: f64,
	pub width: f64,
	pub height: f64,
	pub day: Day,
}

/// Compute bar-plot columns in `width` × `height` for `days` up to `ceiling`.
pub fn columns(days: &[Day], width: f64, height: f64, ceiling: u64) -> Vec<Column> {
	let count = days.len().max(1) as f64;
	let band = width / count;
	let col_width = (band - 2.0).clamp(2.0, 24.0);
	let ceil = ceiling.max(1) as f64;
	days.iter()
		.enumerate()
		.map(|(index, day)| {
			let col_height = ((day.visitors as f64) / ceil) * height;
			Column {
				x: (index as f64) * band + (band - col_width) / 2.0,
				y: height - col_height,
				width: col_width,
				height: col_height,
				day: day.clone(),
			}
		})
		.collect()
}

/// SVG path for one bar: square baseline, 4-unit rounded top corners.
pub fn column_path(col: &Column) -> String {
	if col.height <= 0.0 {
		return String::new();
	}
	let radius = 4.0_f64.min(col.width / 2.0).min(col.height);
	let bottom = col.y + col.height;
	format!(
		"M{x},{bottom}V{top_r}Q{x},{y} {x_r},{y}H{x_w_r}Q{x_w},{y} {x_w},{top_r}V{bottom}Z",
		x = col.x,
		y = col.y,
		top_r = col.y + radius,
		x_r = col.x + radius,
		x_w_r = col.x + col.width - radius,
		x_w = col.x + col.width,
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn formats_counts_deltas_durations_and_dates() {
		assert_eq!(format_count(1_284), "1,284");
		assert_eq!(format_count(12_900), "12.9K");
		assert_eq!(format_share(0.4321), "43%");
		assert_eq!(format_seconds(45.0), "45s");
		assert_eq!(format_seconds(185.0), "3m 05s");
		assert_eq!(format_seconds(3720.0), "1h 02m");
		assert_eq!(format_change(112.0, 100.0), "+12%");
		assert_eq!(format_change(97.0, 100.0), "\u{2212}3%");
		assert_eq!(format_change(5.0, 0.0), "new");
		assert_eq!(format_change(5.0, 5.0), "no change");
		assert_eq!(format_money(2900, "usd"), "$29");
		assert_eq!(format_money(450, "eur"), "\u{20ac}4.50");
		assert_eq!(end_of_day("2026-12-09"), Some(1_796_860_799));
		assert_eq!(format_day(1_768_003_200_000), "Jan 10");
		assert_eq!(format_long_date("2026-12-09"), "9 December 2026");
		assert_eq!(nice_ceiling(0), 1);
		assert_eq!(nice_ceiling(37), 50);
	}
}
