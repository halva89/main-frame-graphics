use winit::keyboard::KeyCode;

#[derive(Debug, Clone)]
pub struct Bind {
    pub key: KeyCode,
    pub body: String,
}

// `i` points at `bind`; after parsing it points after `.bind`.
pub fn parse_bind(lines: &[&str], i: &mut usize) -> Option<Bind> {
    let start = *i;
    *i += 1;
    let Some(key_line) = lines.get(*i).map(|line| line.trim()) else {
        eprintln!("[Bind] Missing key after line {}", start + 1);
        return None;
    };
    let key = match key_line.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["key", name] => parse_key(name),
        _ => None,
    };
    *i += 1;

    let body_start = *i;
    while *i < lines.len() && lines[*i].trim() != ".bind" {
        *i += 1;
    }
    if *i == lines.len() {
        eprintln!("[Bind] Missing .bind after line {}", start + 1);
        return None;
    }
    let body = lines[body_start..*i].join("\n");
    *i += 1;
    if body.trim().is_empty() {
        eprintln!("[Bind] Empty body at line {}", start + 1);
        return None;
    }
    let Some(key) = key else {
        eprintln!("[Bind] Invalid key at line {} (use an uppercase key name)", start + 2);
        return None;
    };
    Some(Bind { key, body })
}

pub fn parse_key(name: &str) -> Option<KeyCode> {
    if name != name.to_ascii_uppercase() { return None; }
    Some(match name {
        "A" => KeyCode::KeyA, "B" => KeyCode::KeyB, "C" => KeyCode::KeyC,
        "D" => KeyCode::KeyD, "E" => KeyCode::KeyE, "F" => KeyCode::KeyF,
        "G" => KeyCode::KeyG, "H" => KeyCode::KeyH, "I" => KeyCode::KeyI,
        "J" => KeyCode::KeyJ, "K" => KeyCode::KeyK, "L" => KeyCode::KeyL,
        "M" => KeyCode::KeyM, "N" => KeyCode::KeyN, "O" => KeyCode::KeyO,
        "P" => KeyCode::KeyP, "Q" => KeyCode::KeyQ, "R" => KeyCode::KeyR,
        "S" => KeyCode::KeyS, "T" => KeyCode::KeyT, "U" => KeyCode::KeyU,
        "V" => KeyCode::KeyV, "W" => KeyCode::KeyW, "X" => KeyCode::KeyX,
        "Y" => KeyCode::KeyY, "Z" => KeyCode::KeyZ,
        "0" => KeyCode::Digit0, "1" => KeyCode::Digit1, "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3, "4" => KeyCode::Digit4, "5" => KeyCode::Digit5,
        "6" => KeyCode::Digit6, "7" => KeyCode::Digit7, "8" => KeyCode::Digit8,
        "9" => KeyCode::Digit9,
        "F1" => KeyCode::F1, "F2" => KeyCode::F2, "F3" => KeyCode::F3,
        "F4" => KeyCode::F4, "F5" => KeyCode::F5, "F6" => KeyCode::F6,
        "F7" => KeyCode::F7, "F8" => KeyCode::F8, "F9" => KeyCode::F9,
        "F10" => KeyCode::F10, "F11" => KeyCode::F11, "F12" => KeyCode::F12,
        "SPACE" => KeyCode::Space, "ENTER" => KeyCode::Enter,
        "ESCAPE" | "ESC" => KeyCode::Escape,
        "TAB" => KeyCode::Tab, "BACKSPACE" => KeyCode::Backspace,
        "ARROWUP" | "UP" => KeyCode::ArrowUp,
        "ARROWDOWN" | "DOWN" => KeyCode::ArrowDown,
        "ARROWLEFT" | "LEFT" => KeyCode::ArrowLeft,
        "ARROWRIGHT" | "RIGHT" => KeyCode::ArrowRight,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uppercase_key_and_body() {
        let lines = ["bind", "key F2", "wireframe toggle", "cube", "1", "1 0 0", ".bind", "sphere"];
        let mut i = 0;
        let bind = parse_bind(&lines, &mut i).unwrap();
        assert_eq!(bind.key, KeyCode::F2);
        assert_eq!(bind.body, "wireframe toggle\ncube\n1\n1 0 0");
        assert_eq!(i, 7);
        assert_eq!(parse_key("f2"), None);
    }
}
