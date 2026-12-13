//! Parses the "Performance budgets" table from `docs/src/guides/performance.md`
//! at startup so the landing page's numbers stay in sync with the repository.

use std::fs;
use std::path::Path;

/// A duration parsed from a cell (in seconds, with the display text).
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
	pub seconds: f64,
	pub text: String,
}

/// One row of the `## Performance budgets` table.
#[derive(Clone, Debug, PartialEq)]
pub struct Budget {
	pub metric: String,
	pub budget_text: String,
	pub today_text: String,
	pub budget: Option<Measure>,
	pub today: Option<Measure>,
}

/// Parses `0.29 µs`, `< 2 ms`, or `24 ms`.
pub fn parse_duration(cell: &str) -> Option<Measure> {
	let trimmed = cell.trim();
	let rest = trimmed.strip_prefix('<').unwrap_or(trimmed).trim_start();
	let (value_part, unit) = [
		("µs", 1e-6_f64),
		("us", 1e-6_f64),
		("ms", 1e-3_f64),
		("ns", 1e-9_f64),
		("s", 1.0_f64),
	]
	.into_iter()
	.find_map(|(suffix, factor)| {
		let before = rest.strip_suffix(suffix)?;
		Some((before.trim(), (suffix, factor)))
	})?;

	if value_part.is_empty()
		|| !value_part
			.chars()
			.all(|ch| ch.is_ascii_digit() || ch == '.' || ch == ',')
	{
		return None;
	}
	let numeric: f64 = value_part.replace(',', "").parse().ok()?;
	Some(Measure {
		seconds: numeric * unit.1,
		text: format!("{value_part} {}", unit.0),
	})
}

fn trailing_unit(part: &str) -> Option<&'static str> {
	let trimmed = part.trim_end();
	["µs", "us", "ms", "ns", "s"]
		.into_iter()
		.find(|suffix| trimmed.ends_with(suffix))
}

/// Extracts the first duration in a paired cell (`83 µs / 1.4 ms` or `19 / 7 / 2.4 ms`).
pub fn first_duration(cell: &str) -> Option<Measure> {
	let parts: Vec<&str> = cell.split('/').map(str::trim).collect();
	let first = *parts.first()?;
	let last_unit = parts.last().and_then(|last| trailing_unit(last));
	if let Some(unit) = last_unit
		&& trailing_unit(first).is_none()
	{
		parse_duration(&format!("{first} {unit}"))
	} else {
		parse_duration(first)
	}
}

fn strip_footnotes(cell: &str) -> String {
	cell.chars()
		.filter(|ch| !matches!(ch, '¹' | '²' | '³' | '⁴'))
		.collect::<String>()
		.trim()
		.to_owned()
}

/// Parses every row in `## Performance budgets` from `markdown`.
pub fn parse_budget_table(markdown: &str) -> Result<Vec<Budget>, String> {
	let section = markdown
		.split("\n## Performance budgets")
		.nth(1)
		.or_else(|| markdown.strip_prefix("## Performance budgets"))
		.ok_or_else(|| "performance.md has no '## Performance budgets' section".to_owned())?;

	// Stop at the next H2 if there is one.
	let section = section.split("\n## ").next().unwrap_or(section);
	let rows: Vec<&str> = section
		.lines()
		.filter(|line| line.starts_with('|'))
		.skip(2)
		.collect();
	if rows.is_empty() {
		return Err("performance.md's budget table is empty".to_owned());
	}

	Ok(rows
		.into_iter()
		.map(|row| {
			let cells: Vec<&str> = row.split('|').skip(1).map(str::trim).collect();
			let metric = strip_footnotes(cells.first().copied().unwrap_or(""));
			let budget_text = cells.get(1).copied().unwrap_or("").to_owned();
			let today_text = cells.get(2).copied().unwrap_or("").to_owned();
			let budget = first_duration(&budget_text);
			let today = first_duration(&today_text);
			let (budget, today) = match (budget, today) {
				(Some(b), Some(t)) => (Some(b), Some(t)),
				_ => (None, None),
			};
			Budget {
				metric,
				budget_text,
				today_text,
				budget,
				today,
			}
		})
		.collect())
}

/// Loads the `Apply one keystroke` measured figure from `docs/src/guides/performance.md`.
pub fn load_keystroke_budget_text(content_root: &Path) -> Result<String, String> {
	let path = content_root.join("docs/src/guides/performance.md");
	let markdown = fs::read_to_string(&path)
		.map_err(|err| format!("failed to read {}: {err}", path.display()))?;
	let rows = parse_budget_table(&markdown)?;
	let found = rows
		.into_iter()
		.find(|row| row.metric.starts_with("Apply one keystroke") && row.today.is_some())
		.ok_or_else(|| "No measured budget row starts with \"Apply one keystroke\"".to_owned())?;
	Ok(found.today.expect("checked Some").text)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_single_and_paired_durations() {
		assert_eq!(parse_duration("0.29 µs").unwrap().text, "0.29 µs");
		assert_eq!(parse_duration("< 2 ms").unwrap().text, "2 ms");
		assert_eq!(first_duration("19 / 7 / 2.4 ms").unwrap().text, "19 ms");
	}
}
