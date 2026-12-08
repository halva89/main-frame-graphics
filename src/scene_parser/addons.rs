use rand::Rng;
use std::fs;
use std::path::{Path, PathBuf};

pub fn prepare(content: &str, base_dir: &Path, inherited_random: bool, source_path: Option<&Path>) -> Result<(String, bool), String> {
    let mut random_enabled = inherited_random;
    let mut stack = Vec::new();
    if let Some(path) = source_path {
        stack.push(path.canonicalize().map_err(|error| format!("{}: {error}", path.display()))?);
    }
    let prepared = expand(content, base_dir, &mut random_enabled, &mut stack)?;
    Ok((prepared, random_enabled))
}

fn expand(content: &str, base_dir: &Path, random_enabled: &mut bool, stack: &mut Vec<PathBuf>) -> Result<String, String> {
    let mut output = String::new();
    let mut in_bind = false;
    for (number, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if in_bind {
            output.push_str(raw);
            output.push('\n');
            if line == ".bind" { in_bind = false; }
            continue;
        }
        if line == "bind" {
            in_bind = true;
            output.push_str(raw);
            output.push('\n');
            continue;
        }
        if let Some(target) = line.strip_prefix("use ") {
            let target = target.trim().trim_matches('"');
            if target == "random.lib" {
                check_random_manifest()?;
                *random_enabled = true;
            } else if target.ends_with(".mff") {
                let path = base_dir.join(target).canonicalize()
                    .map_err(|error| format!("{}:{}: cannot import {target}: {error}", base_dir.display(), number + 1))?;
                if stack.len() >= 16 || stack.contains(&path) {
                    return Err(format!("{}:{}: recursive or too deep MFF import: {}", base_dir.display(), number + 1, path.display()));
                }
                let imported = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
                stack.push(path.clone());
                output.push_str(&expand(&imported, path.parent().unwrap_or(base_dir), random_enabled, stack)?);
                stack.pop();
            } else {
                return Err(format!("{}:{}: unknown addon or library: {target}", base_dir.display(), number + 1));
            }
            continue;
        }
        if line.starts_with('#') {
            output.push_str(raw);
        } else {
            output.push_str(&evaluate_line(raw, *random_enabled)?);
        }
        output.push('\n');
    }
    Ok(output)
}

fn check_random_manifest() -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|error| error.to_string())?;
    let exe_dir = std::env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf));
    let candidates = [exe_dir.map(|dir| dir.join("addons/random.lib")), Some(cwd.join("addons/random.lib"))];
    for path in candidates.into_iter().flatten() {
        if let Ok(manifest) = fs::read_to_string(&path) {
            let directives: Vec<&str> = manifest.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
            if directives == ["addon random", "functions randnum choice"] { return Ok(()); }
            return Err(format!("invalid random addon manifest: {}", path.display()));
        }
    }
    Err("random.lib not found in addons/ next to the working directory or executable".to_string())
}

fn evaluate_line(line: &str, random_enabled: bool) -> Result<String, String> {
    let mut result = line.to_string();
    for _ in 0..64 {
        let next = [("randnum", result.find("randnum(")), ("choice", result.find("choice("))]
            .into_iter().filter_map(|(name, start)| start.map(|start| (name, start)))
            .min_by_key(|(_, start)| *start);
        let Some((name, start)) = next else { return Ok(result); };
        if !random_enabled { return Err(format!("{name} requires `use random.lib`: {line}")); }
        let open = start + name.len();
        let close = closing_paren(&result, open).ok_or_else(|| format!("unclosed {name} call: {line}"))?;
        let args = split_args(&result[open + 1..close])?;
        let value = match name {
            "randnum" => {
                if args.len() != 2 { return Err(format!("randnum needs exactly two numbers: {line}")); }
                let min = evaluate_line(args[0].trim(), true)?;
                let max = evaluate_line(args[1].trim(), true)?;
                if let (Ok(min), Ok(max)) = (min.parse::<i64>(), max.parse::<i64>()) {
                    if min > max { return Err(format!("randnum minimum exceeds maximum: {line}")); }
                    rand::rng().random_range(min..=max).to_string()
                } else {
                    let min = min.parse::<f64>().map_err(|_| format!("invalid randnum minimum: {line}"))?;
                    let max = max.parse::<f64>().map_err(|_| format!("invalid randnum maximum: {line}"))?;
                    if !min.is_finite() || !max.is_finite() || min > max { return Err(format!("invalid randnum range: {line}")); }
                    rand::rng().random_range(min..=max).to_string()
                }
            }
            "choice" => {
                if args.is_empty() || args.iter().any(|arg| arg.trim().is_empty()) { return Err(format!("choice needs one or more values: {line}")); }
                let index = rand::rng().random_range(0..args.len());
                evaluate_line(args[index].trim(), true)?
            }
            _ => unreachable!(),
        };
        result.replace_range(start..=close, &value);
    }
    Err(format!("too many random expressions: {line}"))
}

fn closing_paren(input: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut quoted = false;
    for (offset, ch) in input[open..].char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                depth -= 1;
                if depth == 0 { return Some(open + offset); }
            }
            _ => {}
        }
    }
    None
}

fn split_args(input: &str) -> Result<Vec<&str>, String> {
    if input.trim().is_empty() { return Ok(Vec::new()); }
    let mut args = Vec::new();
    let mut depth = 0;
    let mut quoted = false;
    let mut start = 0;
    for (index, ch) in input.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                args.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
        if depth < 0 { return Err(format!("invalid choice/randnum arguments: {input}")); }
    }
    if quoted || depth != 0 { return Err(format!("invalid choice/randnum arguments: {input}")); }
    args.push(&input[start..]);
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_functions_require_import_and_keep_ranges() {
        assert!(evaluate_line("pos randnum(5, 10) 0 0", false).is_err());
        for _ in 0..100 {
            let line = evaluate_line("pos randnum(5, 10) choice(-2, 2) randnum(0.5, 1.5)", true).unwrap();
            let values: Vec<f64> = line.split_whitespace().skip(1).map(|part| part.parse().unwrap()).collect();
            assert!((5.0..=10.0).contains(&values[0]));
            assert!(values[1] == -2.0 || values[1] == 2.0);
            assert!((0.5..=1.5).contains(&values[2]));
        }
    }

    #[test]
    fn imports_relative_mff_and_rejects_cycles() {
        let dir = std::env::temp_dir().join(format!("mainframe_addon_test_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("child.mff"), "pos randnum(8, 8) 1 0\ncube\n1\n1 0 0\n").unwrap();
        let (expanded, enabled) = prepare("use random.lib\nuse child.mff\n", &dir, false, None).unwrap();
        assert!(enabled);
        assert!(expanded.contains("pos 8 1 0"));
        fs::write(dir.join("cycle.mff"), "use cycle.mff\n").unwrap();
        assert!(prepare("use cycle.mff\n", &dir, false, None).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bind_functions_are_left_for_key_press() {
        let (expanded, enabled) = prepare("use random.lib\nbind\nkey SPACE\npos randnum(5, 10) 1 0\ncube\n1\n1 1 1\n.bind\n", Path::new("."), false, None).unwrap();
        assert!(enabled);
        assert!(expanded.contains("pos randnum(5, 10)"));
    }
}
