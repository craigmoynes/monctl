pub(crate) fn parse(combo: &str) -> Result<(u32, u32), String> {
    let lower = combo.to_ascii_lowercase();
    let mut parts = lower.split('+');
    let key = parts.next_back().unwrap_or("");
    // ANSI physical key positions from Carbon Events.h, indexed by letter.
    let codes = [
        0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16,
        6,
    ];
    if key.len() != 1 || !key.as_bytes()[0].is_ascii_lowercase() {
        return Err("End the shortcut with a letter, e.g. ctrl+option+b".into());
    }
    let mut modifiers = 0;
    for part in parts {
        let bit = match part {
            "cmd" => 1 << 8,
            "shift" => 1 << 9,
            "option" => 1 << 11,
            "ctrl" => 1 << 12,
            _ => return Err(format!("Unknown modifier '{part}'")),
        };
        if modifiers & bit != 0 {
            return Err(format!("Repeated modifier '{part}'"));
        }
        modifiers |= bit;
    }
    if modifiers & !(1 << 9) == 0 {
        return Err("Include ctrl, option or cmd".into());
    }
    Ok((codes[(key.as_bytes()[0] - b'a') as usize], modifiers))
}
