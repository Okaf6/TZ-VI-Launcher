//! Aircraft height cap for the Xbox Series 1.0.2.1 image, applied in the game
//! process the launcher started. The checks are the ones published for that
//! image: each site is accepted only at its stock value or at the value this
//! writes. Any other byte is left untouched. Off puts the stock values back.
//! The map-bounds site is not part of this. The value is gone when the process
//! exits, apart from the ceiling object, which is put back while the process
//! is still open.

use crate::simpatch;

const EXCESS: u64 = 0x0018_F650;
const AIR: u64 = 0x0651_C2A0;
const AIR_TOP: u64 = AIR + 5 * 4;
const TOP: u64 = 0x0616_1B44;
const TOP_LOAD: u64 = 0x0037_523D;
const CEIL_PTR: u64 = 0x074F_C260;
const CEIL_FLAG: u64 = 0x452;
const CEIL_VALUE: u64 = 0x45C;
const LOAD_AT: u64 = 0x00B8_4932;
const TEST_AT: u64 = 0x00B8_4B38;

const JE: u8 = 0x74;
const JMP: u8 = 0xEB;
const NO_CEIL: f32 = 100_000.0;
const STOCK_TOP: f32 = 5_400.0;

const LOAD: [u8; 7] = [0x4C, 0x8B, 0x35, 0x27, 0x79, 0x97, 0x06];
const TEST: [u8; 8] = [0x41, 0xF6, 0x86, 0x52, 0x04, 0x00, 0x00, 0x02];
const EXCESS_BYTES: [u8; 15] = [0x48, 0x85, 0xC9, JE, 0x0A, 0x80, 0x79, 0x30, 0x02, 0x0F, 0x84, 0x11, 0x00, 0x00, 0x00];
const TOP_LOAD_BYTES: [u8; 8] = [0xC5, 0xFA, 0x10, 0x15, 0xFF, 0xC8, 0xDE, 0x05];

/// What this launcher changed, so Off can put the ceiling object back.
#[derive(Clone, Copy, Default)]
pub struct Hold {
    /// This session raised the cap, so Off is allowed to put the stock values back.
    pub claimed: bool,
    pub ceil: u64,
    pub ceil_flags: u8,
    pub ceil_value: f32,
    pub ceil_known: bool,
}

/// True when every site is the stock pattern or the pattern this writes.
pub(crate) fn image_matches(load: &[u8], test: &[u8], excess: &[u8], air: &[f32], top_load: &[u8], top: f32) -> bool {
    if load != LOAD || test != TEST || top_load != TOP_LOAD_BYTES || air.len() < 6 {
        return false;
    }
    if excess.len() < EXCESS_BYTES.len() {
        return false;
    }
    let mut excess_stock = excess[..EXCESS_BYTES.len()].to_vec();
    if excess_stock[3] == JMP {
        excess_stock[3] = JE;
    }
    if excess_stock != EXCESS_BYTES {
        return false;
    }
    let heights = [0.0f32, 800.0, 2000.0, 1.0, 1.0];
    if air[..5] != heights || (air[5] != 0.0 && air[5] != 1.0) {
        return false;
    }
    top == STOCK_TOP || top == NO_CEIL
}

pub(crate) fn sync(root: u32, on: bool, hold: &mut Hold) -> String {
    #[cfg(windows)]
    {
        sync_win(root, on, hold)
    }
    #[cfg(not(windows))]
    {
        let _ = (root, on, hold);
        "The height cap runs on Windows.".into()
    }
}

#[cfg(windows)]
fn sync_win(root: u32, on: bool, hold: &mut Hold) -> String {
    if !on && !hold.claimed {
        return "Off. The game keeps its own height.".into();
    }
    let Some(module) = simpatch::find_title(root) else {
        return "Waiting for the game image. The height cap is written once that image is loaded.".into();
    };
    let Some(handle) = simpatch::open_target(module.pid) else {
        return "Could not open the game process. Nothing was written.".into();
    };
    let result = apply(handle, module.base, on, hold);
    unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
    result
}

#[cfg(windows)]
fn apply(handle: windows_sys::Win32::Foundation::HANDLE, base: u64, on: bool, hold: &mut Hold) -> String {
    let load = match simpatch::read_bytes(handle, base + LOAD_AT, LOAD.len()) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let test = match simpatch::read_bytes(handle, base + TEST_AT, TEST.len()) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let excess = match simpatch::read_bytes(handle, base + EXCESS, EXCESS_BYTES.len()) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let air_bytes = match simpatch::read_bytes(handle, base + AIR, 24) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let top_load = match simpatch::read_bytes(handle, base + TOP_LOAD, TOP_LOAD_BYTES.len()) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let top = match read_f32(handle, base + TOP) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let air = floats(&air_bytes);
    if !image_matches(&load, &test, &excess, &air, &top_load, top) {
        return "This game image is not the 1.0.2.1 build the height cap knows. Nothing was written.".into();
    }
    if on {
        if let Err(e) = raise(handle, base, &excess, air[5], top) {
            return e;
        }
        hold.claimed = true;
        let ceil = hold_ceiling(handle, base, hold);
        match ceil {
            Ok(()) => "Applied. Aircraft are no longer stopped at the game's height, on this image only.".into(),
            Err(e) => format!("The height sites were raised. The ceiling object was left alone: {e}"),
        }
    } else if hold.claimed {
        match lower(handle, base, &excess, air[5], top, hold) {
            Ok(msg) => msg,
            Err(e) => e,
        }
    } else {
        "Off. The game keeps its own height.".into()
    }
}

#[cfg(windows)]
fn raise(handle: windows_sys::Win32::Foundation::HANDLE, base: u64, excess: &[u8], air_top: f32, top: f32) -> Result<(), String> {
    if excess[3] != JMP {
        simpatch::write_bytes(handle, base + EXCESS + 3, &[JMP])?;
    }
    if air_top != 1.0 {
        simpatch::write_bytes(handle, base + AIR_TOP, &1.0f32.to_le_bytes())?;
    }
    if top != NO_CEIL {
        simpatch::write_bytes(handle, base + TOP, &NO_CEIL.to_le_bytes())?;
    }
    Ok(())
}

#[cfg(windows)]
fn lower(
    handle: windows_sys::Win32::Foundation::HANDLE,
    base: u64,
    excess: &[u8],
    air_top: f32,
    top: f32,
    hold: &mut Hold,
) -> Result<String, String> {
    let mut changed = false;
    if excess[3] == JMP {
        simpatch::write_bytes(handle, base + EXCESS + 3, &[JE])?;
        changed = true;
    }
    if air_top == 1.0 {
        simpatch::write_bytes(handle, base + AIR_TOP, &0.0f32.to_le_bytes())?;
        changed = true;
    }
    if top == NO_CEIL {
        simpatch::write_bytes(handle, base + TOP, &STOCK_TOP.to_le_bytes())?;
        changed = true;
    }
    let ceil = restore_ceiling(handle, base, hold)?;
    changed |= ceil;
    if changed {
        Ok("Restored the game's height cap.".into())
    } else {
        Ok("Off. The game keeps its own height.".into())
    }
}

#[cfg(windows)]
fn hold_ceiling(handle: windows_sys::Win32::Foundation::HANDLE, base: u64, hold: &mut Hold) -> Result<(), String> {
    let ptr = read_u64(handle, base + CEIL_PTR)?;
    if ptr == 0 {
        return Ok(());
    }
    let flags = simpatch::read_bytes(handle, ptr + CEIL_FLAG, 1)?[0];
    let value = read_f32(handle, ptr + CEIL_VALUE)?;
    if !value.is_finite() {
        return Err("the ceiling value is not a number".into());
    }
    if hold.ceil != ptr {
        let ours = value == NO_CEIL;
        hold.ceil = ptr;
        hold.ceil_known = true;
        hold.ceil_flags = if ours { flags & !2 } else { flags };
        hold.ceil_value = if ours { 0.0 } else { value };
    }
    if value != NO_CEIL {
        simpatch::write_bytes(handle, ptr + CEIL_VALUE, &NO_CEIL.to_le_bytes())?;
    }
    if flags & 2 == 0 {
        simpatch::write_bytes(handle, ptr + CEIL_FLAG, &[flags | 2])?;
    }
    Ok(())
}

#[cfg(windows)]
fn restore_ceiling(handle: windows_sys::Win32::Foundation::HANDLE, base: u64, hold: &mut Hold) -> Result<bool, String> {
    if !hold.ceil_known || hold.ceil == 0 {
        *hold = Hold::default();
        return Ok(false);
    }
    let ptr = read_u64(handle, base + CEIL_PTR).unwrap_or(0);
    if ptr != hold.ceil {
        *hold = Hold::default();
        return Ok(false);
    }
    simpatch::write_bytes(handle, ptr + CEIL_VALUE, &hold.ceil_value.to_le_bytes())?;
    let flags = simpatch::read_bytes(handle, ptr + CEIL_FLAG, 1)?[0];
    let restored = if hold.ceil_flags & 2 == 0 { flags & !2 } else { flags | 2 };
    if restored != flags {
        simpatch::write_bytes(handle, ptr + CEIL_FLAG, &[restored])?;
    }
    *hold = Hold::default();
    Ok(true)
}

#[cfg(windows)]
fn read_f32(handle: windows_sys::Win32::Foundation::HANDLE, address: u64) -> Result<f32, String> {
    let buf = simpatch::read_bytes(handle, address, 4)?;
    Ok(f32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]))
}

#[cfg(windows)]
fn read_u64(handle: windows_sys::Win32::Foundation::HANDLE, address: u64) -> Result<u64, String> {
    let buf = simpatch::read_bytes(handle, address, 8)?;
    let mut b = [0u8; 8];
    b.copy_from_slice(&buf);
    Ok(u64::from_le_bytes(b))
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock_air() -> [f32; 6] {
        [0.0, 800.0, 2000.0, 1.0, 1.0, 0.0]
    }

    #[test]
    fn only_the_known_height_bytes_match() {
        let mut excess = EXCESS_BYTES.to_vec();
        assert!(image_matches(&LOAD, &TEST, &excess, &stock_air(), &TOP_LOAD_BYTES, STOCK_TOP));
        excess[3] = JMP;
        let mut raised = stock_air();
        raised[5] = 1.0;
        assert!(image_matches(&LOAD, &TEST, &excess, &raised, &TOP_LOAD_BYTES, NO_CEIL));
        excess[3] = 0x90;
        assert!(!image_matches(&LOAD, &TEST, &excess, &raised, &TOP_LOAD_BYTES, NO_CEIL));
        assert!(!image_matches(&LOAD, &TEST, &EXCESS_BYTES, &stock_air(), &TOP_LOAD_BYTES, 1000.0));
        let mut air = stock_air();
        air[2] = 1500.0;
        assert!(!image_matches(&LOAD, &TEST, &EXCESS_BYTES, &air, &TOP_LOAD_BYTES, STOCK_TOP));
    }
}
