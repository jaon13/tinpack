//! Pure-Rust ICO/PNG parser and Windows PE icon resource injector (`RT_ICON` / `RT_GROUP_ICON`).

use std::fs;
use std::path::Path;

use crate::error::{Result, TinPackError};

const PNG_MAGIC: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// Parsed Windows `.ico` payload ready for `UpdateResourceW`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedIco {
    /// Serialized `GRPICONDIR` header plus 14-byte `GRPICONDIRENTRY` table.
    pub group_bytes: Vec<u8>,
    /// Raw icon frame payloads (PNG or DIB), indexed `1..=frames.len()` in `RT_ICON`.
    pub frames: Vec<Vec<u8>>,
}

/// Parse an `.ico` byte buffer into its `RT_GROUP_ICON` directory and `RT_ICON` frame payloads.
pub fn parse_ico_bytes(data: &[u8]) -> Result<ParsedIco> {
    if data.len() < 6 {
        return Err(TinPackError::InvalidArg(
            "ICO data is shorter than 6-byte ICONDIR header".to_owned(),
        ));
    }
    let reserved = read_u16_le(data, 0);
    let ico_type = read_u16_le(data, 2);
    let count = usize::from(read_u16_le(data, 4));
    if reserved != 0 || ico_type != 1 || count == 0 {
        return Err(TinPackError::InvalidArg(format!(
            "invalid ICO header (reserved={reserved}, type={ico_type}, count={count})"
        )));
    }
    let dir_end =
        6usize
            .checked_add(count.checked_mul(16).ok_or_else(|| {
                TinPackError::InvalidArg("ICO directory size overflow".to_owned())
            })?)
            .ok_or_else(|| TinPackError::InvalidArg("ICO directory offset overflow".to_owned()))?;
    if data.len() < dir_end {
        return Err(TinPackError::InvalidArg(format!(
            "ICO data truncated: expected at least {dir_end} bytes for directory, got {}",
            data.len()
        )));
    }

    let mut group_bytes = Vec::with_capacity(6 + count * 14);
    group_bytes.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    group_bytes.extend_from_slice(&1u16.to_le_bytes()); // idType = 1 (icon)
    let count_u16 = u16::try_from(count)
        .map_err(|_| TinPackError::InvalidArg("ICO frame count exceeds u16".to_owned()))?;
    group_bytes.extend_from_slice(&count_u16.to_le_bytes());

    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let entry_off = 6 + i * 16;
        let width = data[entry_off];
        let height = data[entry_off + 1];
        let color_count = data[entry_off + 2];
        let b_reserved = data[entry_off + 3];
        let planes = read_u16_le(data, entry_off + 4);
        let bit_count = read_u16_le(data, entry_off + 6);
        let bytes_in_res = read_u32_le(data, entry_off + 8);
        let image_offset = read_u32_le(data, entry_off + 12);

        let start = usize::try_from(image_offset)
            .map_err(|_| TinPackError::InvalidArg(format!("ICO frame {i} offset overflow")))?;
        let size = usize::try_from(bytes_in_res)
            .map_err(|_| TinPackError::InvalidArg(format!("ICO frame {i} size overflow")))?;
        let end = start
            .checked_add(size)
            .ok_or_else(|| TinPackError::InvalidArg(format!("ICO frame {i} range overflow")))?;
        if size == 0 || end > data.len() {
            return Err(TinPackError::InvalidArg(format!(
                "ICO frame {i} out of bounds (offset={start}, size={size}, total={})",
                data.len()
            )));
        }

        let res_id = u16::try_from(i + 1)
            .map_err(|_| TinPackError::InvalidArg("ICO frame ID exceeds u16".to_owned()))?;

        // GRPICONDIRENTRY is 14 bytes (2-byte nID replaces 4-byte dwImageOffset).
        group_bytes.push(width);
        group_bytes.push(height);
        group_bytes.push(color_count);
        group_bytes.push(b_reserved);
        group_bytes.extend_from_slice(&planes.to_le_bytes());
        group_bytes.extend_from_slice(&bit_count.to_le_bytes());
        group_bytes.extend_from_slice(&bytes_in_res.to_le_bytes());
        group_bytes.extend_from_slice(&res_id.to_le_bytes());

        frames.push(data[start..end].to_vec());
    }

    Ok(ParsedIco {
        group_bytes,
        frames,
    })
}

/// Wrap a single PNG image buffer into a valid 1-entry Windows `.ico` container.
pub fn wrap_png_as_ico(png: &[u8]) -> Result<Vec<u8>> {
    if png.len() < 24 || png[0..8] != PNG_MAGIC || &png[12..16] != b"IHDR" {
        return Err(TinPackError::InvalidArg(
            "invalid PNG header; expected PNG signature and IHDR chunk".to_owned(),
        ));
    }
    let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let height = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    if width == 0 || height == 0 {
        return Err(TinPackError::InvalidArg(
            "PNG dimensions must be non-zero".to_owned(),
        ));
    }
    let b_width = if width >= 256 { 0 } else { width as u8 };
    let b_height = if height >= 256 { 0 } else { height as u8 };
    let png_len = u32::try_from(png.len())
        .map_err(|_| TinPackError::InvalidArg("PNG payload exceeds u32 length".to_owned()))?;

    let mut out = Vec::with_capacity(22 + png.len());
    // ICONDIR (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY (16 bytes)
    out.push(b_width);
    out.push(b_height);
    out.push(0); // bColorCount
    out.push(0); // bReserved
    out.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
    out.extend_from_slice(&png_len.to_le_bytes()); // dwBytesInRes
    out.extend_from_slice(&22u32.to_le_bytes()); // dwImageOffset
    out.extend_from_slice(png);
    Ok(out)
}

/// Replace all `RT_ICON` / `RT_GROUP_ICON` resources in `exe_path` with the icon at `icon_path`.
///
/// Accepts either `.ico` files or `.png` files (automatically wrapped as a 1-frame PNG-in-ICO).
/// On non-Windows hosts this is a no-op returning `Ok(())`.
pub fn embed_icon_into_exe(exe_path: &Path, icon_path: &Path) -> Result<()> {
    let raw = fs::read(icon_path).map_err(|e| TinPackError::io(icon_path, e))?;
    let parsed = if raw.len() >= PNG_MAGIC.len() && raw[0..PNG_MAGIC.len()] == PNG_MAGIC {
        let ico = wrap_png_as_ico(&raw)?;
        parse_ico_bytes(&ico)?
    } else {
        parse_ico_bytes(&raw)?
    };
    imp::embed_parsed_icon(exe_path, &parsed)
}

fn read_u16_le(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    use windows_sys::Win32::Foundation::{BOOL, FreeLibrary, GetLastError, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, EnumResourceLanguagesW, EnumResourceNamesW,
        LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW, UpdateResourceW,
    };

    use super::ParsedIco;
    use crate::error::{Result, TinPackError};

    const RT_ICON_ID: usize = 3;
    const RT_GROUP_ICON_ID: usize = 14;
    const MAX_INTRESOURCE_ID: usize = 0xFFFF;

    #[derive(Clone)]
    enum ResName {
        Id(usize),
        Wide(Vec<u16>),
    }

    impl ResName {
        fn as_ptr(&self) -> *const u16 {
            match self {
                Self::Id(id) => *id as *const u16,
                Self::Wide(buf) => buf.as_ptr(),
            }
        }
    }

    struct ExistingIconRes {
        res_type_id: usize,
        name: ResName,
        lang: u16,
    }

    struct EnumNamesCtx {
        res_type_id: usize,
        entries: Vec<ExistingIconRes>,
    }

    struct EnumLangsCtx<'a> {
        res_type_id: usize,
        name: &'a ResName,
        entries: &'a mut Vec<ExistingIconRes>,
    }

    fn to_wide_null(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn last_error() -> u32 {
        // SAFETY: `GetLastError` takes no pointers and reads the calling thread's error slot.
        unsafe { GetLastError() }
    }

    fn clone_res_name(lp_name: *const u16) -> ResName {
        let addr = lp_name as usize;
        if addr <= MAX_INTRESOURCE_ID {
            return ResName::Id(addr);
        }
        let mut buf = Vec::new();
        let mut offset = 0usize;
        // SAFETY: Windows passes a valid null-terminated UTF-16 string whenever `lp_name` is
        // above `0xFFFF` (i.e., not an `MAKEINTRESOURCEW` integer ID).
        unsafe {
            loop {
                let unit = *lp_name.add(offset);
                buf.push(unit);
                if unit == 0 {
                    break;
                }
                offset += 1;
            }
        }
        ResName::Wide(buf)
    }

    unsafe extern "system" fn enum_langs_cb(
        _hmod: HMODULE,
        _lp_type: *const u16,
        _lp_name: *const u16,
        w_language: u16,
        l_param: isize,
    ) -> BOOL {
        // SAFETY: `l_param` points to a stack-local `EnumLangsCtx` for the duration of
        // `EnumResourceLanguagesW`.
        let ctx = unsafe { &mut *(l_param as *mut EnumLangsCtx<'_>) };
        ctx.entries.push(ExistingIconRes {
            res_type_id: ctx.res_type_id,
            name: ctx.name.clone(),
            lang: w_language,
        });
        1
    }

    unsafe extern "system" fn enum_names_cb(
        hmod: HMODULE,
        lp_type: *const u16,
        lp_name: *const u16,
        l_param: isize,
    ) -> BOOL {
        // SAFETY: `l_param` points to a stack-local `EnumNamesCtx` for the duration of
        // `EnumResourceNamesW`.
        let ctx = unsafe { &mut *(l_param as *mut EnumNamesCtx) };
        let name = clone_res_name(lp_name);
        let mut lang_ctx = EnumLangsCtx {
            res_type_id: ctx.res_type_id,
            name: &name,
            entries: &mut ctx.entries,
        };
        // SAFETY: `hmod` is a valid loaded datafile module, `lp_type`/`name` originate from the
        // resource directory, and `lang_ctx` lives until `EnumResourceLanguagesW` returns.
        unsafe {
            let _ok = EnumResourceLanguagesW(
                hmod,
                lp_type,
                name.as_ptr(),
                Some(enum_langs_cb),
                (&raw mut lang_ctx) as isize,
            );
        }
        1
    }

    fn enumerate_existing_icons(wide_exe: &[u16]) -> Vec<ExistingIconRes> {
        // SAFETY: `wide_exe` is a valid null-terminated UTF-16 path. Loading as datafile/image
        // maps resources read-only without executing entry points or DllMain.
        let hmod = unsafe {
            LoadLibraryExW(
                wide_exe.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
            )
        };
        if hmod.is_null() {
            return Vec::new();
        }
        let mut collected = Vec::new();
        for res_type_id in [RT_GROUP_ICON_ID, RT_ICON_ID] {
            let mut ctx = EnumNamesCtx {
                res_type_id,
                entries: Vec::new(),
            };
            // SAFETY: `hmod` is valid, `res_type_id` is a valid integer resource type ID, and
            // `ctx` stays alive for the synchronous enumeration call.
            unsafe {
                let _ok = EnumResourceNamesW(
                    hmod,
                    res_type_id as *const u16,
                    Some(enum_names_cb),
                    (&raw mut ctx) as isize,
                );
            }
            collected.extend(ctx.entries);
        }
        // SAFETY: Release the datafile mapping before calling `BeginUpdateResourceW` so Windows
        // does not reject the write with a sharing violation.
        unsafe {
            let _freed = FreeLibrary(hmod);
        }
        collected
    }

    pub(super) fn embed_parsed_icon(exe_path: &Path, ico: &ParsedIco) -> Result<()> {
        let wide_exe = to_wide_null(exe_path.as_os_str());
        let existing = enumerate_existing_icons(&wide_exe);

        // SAFETY: `wide_exe` is a valid null-terminated UTF-16 path. Passing `0` preserves
        // unrelated PE resources (version info, manifests, etc.).
        let update_handle = unsafe { BeginUpdateResourceW(wide_exe.as_ptr(), 0) };
        if update_handle.is_null() {
            return Err(TinPackError::Win32(format!(
                "BeginUpdateResourceW failed for '{}' (error {})",
                exe_path.display(),
                last_error()
            )));
        }

        // Delete every pre-existing RT_GROUP_ICON / RT_ICON entry regardless of language ID.
        for item in &existing {
            // SAFETY: `update_handle` is live; passing null data with length 0 deletes the
            // matching `(type, name, lang)` resource entry.
            let ok = unsafe {
                UpdateResourceW(
                    update_handle,
                    item.res_type_id as *const u16,
                    item.name.as_ptr(),
                    item.lang,
                    ptr::null(),
                    0,
                )
            };
            if ok == 0 {
                let code = last_error();
                // SAFETY: Discard staged resource edits before returning error.
                unsafe {
                    let _aborted = EndUpdateResourceW(update_handle, 1);
                }
                return Err(TinPackError::Win32(format!(
                    "UpdateResourceW delete failed for '{}' (type={}, lang={}, error {code})",
                    exe_path.display(),
                    item.res_type_id,
                    item.lang
                )));
            }
        }

        // Write each RT_ICON frame (ID 1..=N, language-neutral 0).
        for (idx, frame) in ico.frames.iter().enumerate() {
            let res_id = idx + 1;
            let len = match u32::try_from(frame.len()) {
                Ok(n) => n,
                Err(_) => {
                    // SAFETY: Discard staged resource edits on size overflow.
                    unsafe {
                        let _aborted = EndUpdateResourceW(update_handle, 1);
                    }
                    return Err(TinPackError::InvalidArg(format!(
                        "ICO frame {res_id} exceeds u32 length"
                    )));
                }
            };
            // SAFETY: `update_handle` is live, `frame.as_ptr()` stays valid for `len` bytes.
            let ok = unsafe {
                UpdateResourceW(
                    update_handle,
                    RT_ICON_ID as *const u16,
                    res_id as *const u16,
                    0,
                    frame.as_ptr().cast(),
                    len,
                )
            };
            if ok == 0 {
                let code = last_error();
                // SAFETY: Discard staged resource edits before returning error.
                unsafe {
                    let _aborted = EndUpdateResourceW(update_handle, 1);
                }
                return Err(TinPackError::Win32(format!(
                    "UpdateResourceW RT_ICON #{res_id} failed for '{}' (error {code})",
                    exe_path.display()
                )));
            }
        }

        // Write RT_GROUP_ICON #1 (language-neutral 0).
        let group_len = match u32::try_from(ico.group_bytes.len()) {
            Ok(n) => n,
            Err(_) => {
                // SAFETY: Discard staged resource edits on size overflow.
                unsafe {
                    let _aborted = EndUpdateResourceW(update_handle, 1);
                }
                return Err(TinPackError::InvalidArg(
                    "GRPICONDIR exceeds u32 length".to_owned(),
                ));
            }
        };
        // SAFETY: `update_handle` is live and `ico.group_bytes` stays valid for `group_len` bytes.
        let group_ok = unsafe {
            UpdateResourceW(
                update_handle,
                RT_GROUP_ICON_ID as *const u16,
                ptr::without_provenance(1),
                0,
                ico.group_bytes.as_ptr().cast(),
                group_len,
            )
        };
        if group_ok == 0 {
            let code = last_error();
            // SAFETY: Discard staged resource edits before returning error.
            unsafe {
                let _aborted = EndUpdateResourceW(update_handle, 1);
            }
            return Err(TinPackError::Win32(format!(
                "UpdateResourceW RT_GROUP_ICON failed for '{}' (error {code})",
                exe_path.display()
            )));
        }

        // SAFETY: Commit staged resource edits (`fDiscard = 0`).
        let commit_ok = unsafe { EndUpdateResourceW(update_handle, 0) };
        if commit_ok == 0 {
            return Err(TinPackError::Win32(format!(
                "EndUpdateResourceW failed for '{}' (error {})",
                exe_path.display(),
                last_error()
            )));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    use super::ParsedIco;
    use crate::error::Result;

    pub(super) fn embed_parsed_icon(_exe_path: &Path, _ico: &ParsedIco) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_png(width: u32, height: u32) -> Vec<u8> {
        let mut png = Vec::new();
        png.extend_from_slice(&PNG_MAGIC);
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&width.to_be_bytes());
        png.extend_from_slice(&height.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]); // bit depth, RGBA, compression, filter, interlace
        png.extend_from_slice(&0u32.to_be_bytes()); // dummy CRC
        png
    }

    #[test]
    fn wraps_png_and_parses_grpicon_14_byte_entries() {
        let png = minimal_png(256, 64);
        let ico = wrap_png_as_ico(&png).unwrap();
        assert_eq!(ico.len(), 22 + png.len());
        assert_eq!(ico[6], 0); // 256 encoded as 0 per ICO spec
        assert_eq!(ico[7], 64);

        let parsed = parse_ico_bytes(&ico).unwrap();
        assert_eq!(parsed.frames.len(), 1);
        assert_eq!(parsed.frames[0], png);
        assert_eq!(parsed.group_bytes.len(), 6 + 14);
        assert_eq!(read_u16_le(&parsed.group_bytes, 4), 1); // count = 1
        assert_eq!(read_u16_le(&parsed.group_bytes, 6 + 12), 1); // nID = 1
    }

    #[test]
    fn rejects_invalid_ico_and_png_inputs() {
        assert!(parse_ico_bytes(&[]).is_err());
        assert!(parse_ico_bytes(&[0, 0, 2, 0, 1, 0]).is_err()); // cursor type, not icon
        assert!(wrap_png_as_ico(b"not-a-png").is_err());
        assert!(wrap_png_as_ico(&minimal_png(0, 32)).is_err());

        // Truncated frame payload must fail bounds check.
        let mut bad = vec![0u8; 6 + 16];
        bad[2] = 1;
        bad[4] = 1;
        bad[6 + 8..6 + 12].copy_from_slice(&100u32.to_le_bytes());
        bad[6 + 12..6 + 16].copy_from_slice(&22u32.to_le_bytes());
        assert!(parse_ico_bytes(&bad).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn embeds_icon_into_copied_pe_executable() {
        let dir = tempfile::tempdir().unwrap();
        let exe_copy = dir.path().join("target_copy.exe");
        let icon_file = dir.path().join("icon.png");
        let current_exe = std::env::current_exe().unwrap();
        fs::copy(&current_exe, &exe_copy).unwrap();
        fs::write(&icon_file, minimal_png(64, 64)).unwrap();

        let res = embed_icon_into_exe(&exe_copy, &icon_file);
        assert!(res.is_ok(), "embed_icon_into_exe failed: {res:?}");
    }
}
