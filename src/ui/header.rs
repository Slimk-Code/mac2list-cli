use super::{FRAME_WIDTH, MARGIN};

/// Context bar: `left` anchored, `right` pushed to the frame edge, one rule.
/// `left` is clipped so the two columns always fit inside the frame.
pub fn header(left: &str, right: &str) {
    let right_len = right.chars().count();
    let room = FRAME_WIDTH.saturating_sub(right_len + 1);

    let left: String = if left.chars().count() > room {
        let mut clipped: String = left.chars().take(room.saturating_sub(1)).collect();
        clipped.push('…');
        clipped
    } else {
        left.to_string()
    };

    let pad = FRAME_WIDTH.saturating_sub(left.chars().count() + right_len);
    println!("{MARGIN}{left}{}{right}", " ".repeat(pad));
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));
    println!();
}
