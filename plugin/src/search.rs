//! Guest arena list only. Vanilla sets both labels on every row bind, including
//! when the UI recycles the slot for another format. No room identities or cache.
fn label(mode: u32, flags: u32, format: u8, team_attack: u8) -> Option<&'static [u8]> {
    if mode != 2 || flags & 1 == 0 || format != 4 {
        return None;
    }
    // The six 13.0.5 samples had exactly 0 or 1 at rules[13]. Preserve
    // the vanilla label if we encounter an unfamiliar encoding.
    match team_attack {
        0 => Some(b"Team Attack OFF\0"),
        1 => Some(b"Team Attack ON\0"),
        _ => None,
    }
}

#[cfg(not(test))]
pub mod display {
    use super::label;
    use crate::{base, pointer, rd, readable};
    use skyline::hooks::InlineCtx;

    // Immediately after the game's localized rule setter. X0 holds the
    // temporary pane handle until the game's next release. X20 is this row.
    unsafe fn update(ctx: &InlineCtx) {
        let mode = ctx.registers[22].w();
        let flags = ctx.registers[21].w();
        let row = ctx.registers[20].x() as usize;
        if !readable(row, 0x100) { return; }
        let Some(text) = label(mode, flags, rd(row + 0xff), rd(row + 0x12 + 13)) else { return; };
        let handle = ctx.registers[0].x() as usize;
        if !readable(handle, 0x18) { return; }
        let Some(pane) = pointer(handle + 0x10) else { return; };
        if !readable(pane, 0x281) { return; }
        // Same game text API as the lobby. Keep vanilla color and alignment.
        let set_text: extern "C" fn(usize, *const u8) = core::mem::transmute(base() + 0x37a28a0);
        set_text(pane, text.as_ptr());
    }

    #[skyline::hook(offset=0x1c7f164, inline)]
    pub unsafe fn rule(ctx: &InlineCtx) { update(ctx); }

    #[skyline::hook(offset=0x1c7f194, inline)]
    pub unsafe fn rule_alt(ctx: &InlineCtx) { update(ctx); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_team_rows_are_decoded_independently() {
        for (value, expected) in [(1, "Team Attack ON"), (0, "Team Attack OFF"), (1, "Team Attack ON")] {
            assert_eq!(label(2, 1, 4, value).unwrap(), format!("{expected}\0").as_bytes());
        }
    }

    #[test]
    fn preserve_other_formats_details_and_unrecognized_values() {
        for n in 0..=255 {
            if n != 4 { assert!(label(2, 1, n, 1).is_none()); }
            if n > 1 { assert!(label(2, 1, 4, n).is_none()); }
        }
        assert!(label(2, 0, 4, 0).is_none());
        assert!(label(1, 1, 4, 1).is_none());
        assert!(label(0, 1, 4, 1).is_none());
    }
}
