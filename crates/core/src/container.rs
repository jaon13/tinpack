//! PE-Authenticode-safe single-EXE overlay container reader and writer (`TNPK0001`).

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::{Result, TinPackError};

/// Fixed 8-byte signature for TinPack overlay container footers.
pub const CONTAINER_MAGIC: [u8; 8] = *b"TNPK0001";
/// Current binary container format version.
pub const CONTAINER_FORMAT_VERSION: u32 = 1;
/// Exact serialized byte length of [`ContainerFooter`].
pub const FOOTER_SIZE: usize = 72;

/// Flag indicating `internal/updater.exe` is embedded in the payload.
pub const FLAG_HAS_UPDATER: u32 = 0x01;
/// Flag indicating offline prerequisite installers are embedded in the payload.
pub const FLAG_HAS_PREREQS: u32 = 0x02;

const IMAGE_DIRECTORY_ENTRY_SECURITY: usize = 4;
const PE32_MAGIC: u16 = 0x010B;
const PE32_PLUS_MAGIC: u16 = 0x020B;

/// PE layout details relevant to locating an overlay immediately before Authenticode signatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeLayout {
    pub file_len: u64,
    pub effective_eof: u64,
    pub security_dir_offset: u64,
    pub security_dir_size: u32,
}

impl PeLayout {
    /// Returns `true` when an Authenticode Certificate Table is attached to the PE.
    #[must_use]
    pub fn has_authenticode(&self) -> bool {
        self.security_dir_offset != 0 && self.security_dir_size != 0
    }
}

/// 72-byte Little-Endian container footer placed directly before `effective_eof`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerFooter {
    pub magic: [u8; 8],
    pub format_version: u32,
    pub flags: u32,
    pub payload_offset: u64,
    pub payload_len: u64,
    pub payload_sha256: [u8; 32],
    pub header_crc32: u32,
    pub reserved: u32,
}

impl ContainerFooter {
    /// Construct a new footer and automatically compute `header_crc32`.
    #[must_use]
    pub fn new(
        flags: u32,
        payload_offset: u64,
        payload_len: u64,
        payload_sha256: [u8; 32],
    ) -> Self {
        let mut footer = Self {
            magic: CONTAINER_MAGIC,
            format_version: CONTAINER_FORMAT_VERSION,
            flags,
            payload_offset,
            payload_len,
            payload_sha256,
            header_crc32: 0,
            reserved: 0,
        };
        let bytes = footer.to_bytes();
        footer.header_crc32 = crc32fast::hash(&bytes[..64]);
        footer
    }

    /// Encode this footer into 72 Little-Endian bytes.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; FOOTER_SIZE] {
        let mut buf = [0u8; FOOTER_SIZE];
        buf[0..8].copy_from_slice(&self.magic);
        buf[8..12].copy_from_slice(&self.format_version.to_le_bytes());
        buf[12..16].copy_from_slice(&self.flags.to_le_bytes());
        buf[16..24].copy_from_slice(&self.payload_offset.to_le_bytes());
        buf[24..32].copy_from_slice(&self.payload_len.to_le_bytes());
        buf[32..64].copy_from_slice(&self.payload_sha256);
        buf[64..68].copy_from_slice(&self.header_crc32.to_le_bytes());
        buf[68..72].copy_from_slice(&self.reserved.to_le_bytes());
        buf
    }

    /// Decode and validate a 72-byte footer buffer.
    pub fn from_bytes(buf: &[u8; FOOTER_SIZE]) -> Result<Self> {
        let mut magic = [0u8; 8];
        magic.copy_from_slice(&buf[0..8]);
        if magic != CONTAINER_MAGIC {
            return Err(TinPackError::InvalidFooter("magic mismatch".to_owned()));
        }
        let format_version = read_u32_le(buf, 8);
        if format_version != CONTAINER_FORMAT_VERSION {
            return Err(TinPackError::InvalidFooter(format!(
                "unsupported format version {format_version}"
            )));
        }
        let expected_crc = read_u32_le(buf, 64);
        let actual_crc = crc32fast::hash(&buf[..64]);
        if expected_crc != actual_crc {
            return Err(TinPackError::InvalidFooter(format!(
                "CRC32 mismatch: expected {expected_crc:#010x}, got {actual_crc:#010x}"
            )));
        }
        let mut payload_sha256 = [0u8; 32];
        payload_sha256.copy_from_slice(&buf[32..64]);
        Ok(Self {
            magic,
            format_version,
            flags: read_u32_le(buf, 12),
            payload_offset: read_u64_le(buf, 16),
            payload_len: read_u64_le(buf, 24),
            payload_sha256,
            header_crc32: expected_crc,
            reserved: read_u32_le(buf, 68),
        })
    }

    /// Hex-encoded payload SHA-256 digest.
    #[must_use]
    pub fn payload_sha256_hex(&self) -> String {
        hex::encode(self.payload_sha256)
    }
}

/// Classification of an executable inspected by TinPack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerKind {
    /// Unpacked stub executable (runs as standalone `uninstall.exe` / maintenance binary).
    Standalone,
    /// Packed single-EXE setup package containing an overlay payload and validated footer.
    Packed {
        footer: ContainerFooter,
        has_authenticode: bool,
    },
}

/// Parse PE headers to compute `effective_eof` directly before any Authenticode Certificate Table.
pub fn find_effective_eof<R: Read + Seek>(reader: &mut R) -> Result<PeLayout> {
    let file_len = reader
        .seek(SeekFrom::End(0))
        .map_err(|e| TinPackError::InvalidPe(format!("seek end failed: {e}")))?;
    if file_len < 64 {
        return Err(TinPackError::InvalidPe(
            "file shorter than DOS header".to_owned(),
        ));
    }

    reader
        .seek(SeekFrom::Start(0))
        .map_err(|e| TinPackError::InvalidPe(format!("seek start failed: {e}")))?;
    let mut dos = [0u8; 64];
    reader
        .read_exact(&mut dos)
        .map_err(|e| TinPackError::InvalidPe(format!("read DOS header failed: {e}")))?;
    if &dos[0..2] != b"MZ" {
        return Err(TinPackError::InvalidPe("missing MZ signature".to_owned()));
    }
    let e_lfanew = u64::from(read_u32_le(&dos, 0x3C));
    if e_lfanew + 24 > file_len {
        return Err(TinPackError::InvalidPe("e_lfanew out of bounds".to_owned()));
    }

    reader
        .seek(SeekFrom::Start(e_lfanew))
        .map_err(|e| TinPackError::InvalidPe(format!("seek PE header failed: {e}")))?;
    let mut pe_sig_and_coff = [0u8; 24];
    reader
        .read_exact(&mut pe_sig_and_coff)
        .map_err(|e| TinPackError::InvalidPe(format!("read COFF header failed: {e}")))?;
    if &pe_sig_and_coff[0..4] != b"PE\0\0" {
        return Err(TinPackError::InvalidPe("missing PE signature".to_owned()));
    }
    let opt_size = u64::from(read_u16_le(&pe_sig_and_coff, 20));
    let opt_offset = e_lfanew + 24;
    if opt_size < 2 || opt_offset + opt_size > file_len {
        return Err(TinPackError::InvalidPe(
            "optional header out of bounds".to_owned(),
        ));
    }

    let mut opt_buf = vec![0u8; usize::try_from(opt_size).unwrap_or(0)];
    reader
        .read_exact(&mut opt_buf)
        .map_err(|e| TinPackError::InvalidPe(format!("read optional header failed: {e}")))?;

    let magic = read_u16_le(&opt_buf, 0);
    let (data_dirs_offset, num_rva_offset) = match magic {
        PE32_MAGIC => (96usize, 92usize),
        PE32_PLUS_MAGIC => (112usize, 108usize),
        other => {
            return Err(TinPackError::InvalidPe(format!(
                "unsupported optional header magic {other:#06x}"
            )));
        }
    };

    if opt_buf.len() < num_rva_offset + 4 {
        return Ok(PeLayout {
            file_len,
            effective_eof: file_len,
            security_dir_offset: 0,
            security_dir_size: 0,
        });
    }
    let num_rva = read_u32_le(&opt_buf, num_rva_offset) as usize;
    let sec_entry_offset = data_dirs_offset + IMAGE_DIRECTORY_ENTRY_SECURITY * 8;
    if num_rva <= IMAGE_DIRECTORY_ENTRY_SECURITY || opt_buf.len() < sec_entry_offset + 8 {
        return Ok(PeLayout {
            file_len,
            effective_eof: file_len,
            security_dir_offset: 0,
            security_dir_size: 0,
        });
    }

    // For IMAGE_DIRECTORY_ENTRY_SECURITY, the first field is a raw file offset (not an RVA).
    let sec_offset = u64::from(read_u32_le(&opt_buf, sec_entry_offset));
    let sec_size = read_u32_le(&opt_buf, sec_entry_offset + 4);
    let effective_eof = if sec_offset != 0 && sec_size != 0 && sec_offset <= file_len {
        sec_offset
    } else {
        file_len
    };

    Ok(PeLayout {
        file_len,
        effective_eof,
        security_dir_offset: sec_offset,
        security_dir_size: sec_size,
    })
}

/// Inspect an executable to determine whether it is a packed TinPack setup or a standalone stub.
pub fn inspect_container(exe_path: &Path) -> Result<ContainerKind> {
    let mut file = File::open(exe_path).map_err(|e| TinPackError::io(exe_path, e))?;
    let layout = find_effective_eof(&mut file)?;
    if layout.effective_eof < FOOTER_SIZE as u64 {
        return Ok(ContainerKind::Standalone);
    }

    let footer_pos = layout.effective_eof - FOOTER_SIZE as u64;
    file.seek(SeekFrom::Start(footer_pos))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut buf = [0u8; FOOTER_SIZE];
    file.read_exact(&mut buf)
        .map_err(|e| TinPackError::io(exe_path, e))?;

    if buf[0..8] != CONTAINER_MAGIC {
        return Ok(ContainerKind::Standalone);
    }
    let footer = ContainerFooter::from_bytes(&buf)?;
    let expected_end = footer
        .payload_offset
        .checked_add(footer.payload_len)
        .ok_or_else(|| TinPackError::InvalidFooter("payload bounds overflow".to_owned()))?;
    if expected_end != footer_pos {
        return Err(TinPackError::InvalidFooter(format!(
            "payload end {expected_end} does not match footer start {footer_pos}"
        )));
    }
    Ok(ContainerKind::Packed {
        footer,
        has_authenticode: layout.has_authenticode(),
    })
}

/// Stream-verify the raw compressed payload bytes against `footer.payload_sha256`.
pub fn verify_payload_sha256(exe_path: &Path, footer: &ContainerFooter) -> Result<()> {
    let mut file = File::open(exe_path).map_err(|e| TinPackError::io(exe_path, e))?;
    file.seek(SeekFrom::Start(footer.payload_offset))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut hasher = Sha256::new();
    let mut limited = file.take(footer.payload_len);
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = limited
            .read(&mut buf)
            .map_err(|e| TinPackError::io(exe_path, e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        total += read as u64;
    }
    if total != footer.payload_len {
        return Err(TinPackError::InvalidFooter(format!(
            "truncated payload: expected {} bytes, read {total}",
            footer.payload_len
        )));
    }
    let actual: [u8; 32] = hasher.finalize().into();
    if actual != footer.payload_sha256 {
        return Err(TinPackError::IntegrityMismatch {
            expected: footer.payload_sha256_hex(),
            actual: hex::encode(actual),
        });
    }
    Ok(())
}

/// Combine a bare stub PE executable and a Zstd payload stream into a single TinPack EXE.
pub fn pack_single_exe(
    stub_path: &Path,
    payload_path: &Path,
    out_exe_path: &Path,
    flags: u32,
) -> Result<ContainerFooter> {
    if let Some(parent) = out_exe_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }

    let mut stub_file = File::open(stub_path).map_err(|e| TinPackError::io(stub_path, e))?;
    let mut out_file = File::create(out_exe_path).map_err(|e| TinPackError::io(out_exe_path, e))?;
    let payload_offset =
        io::copy(&mut stub_file, &mut out_file).map_err(|e| TinPackError::io(out_exe_path, e))?;

    let mut payload_file =
        File::open(payload_path).map_err(|e| TinPackError::io(payload_path, e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut payload_len = 0u64;
    loop {
        let read = payload_file
            .read(&mut buf)
            .map_err(|e| TinPackError::io(payload_path, e))?;
        if read == 0 {
            break;
        }
        out_file
            .write_all(&buf[..read])
            .map_err(|e| TinPackError::io(out_exe_path, e))?;
        hasher.update(&buf[..read]);
        payload_len += read as u64;
    }

    let payload_sha256: [u8; 32] = hasher.finalize().into();
    let footer = ContainerFooter::new(flags, payload_offset, payload_len, payload_sha256);
    out_file
        .write_all(&footer.to_bytes())
        .map_err(|e| TinPackError::io(out_exe_path, e))?;
    out_file
        .sync_all()
        .map_err(|e| TinPackError::io(out_exe_path, e))?;

    Ok(footer)
}

fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u64_le(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_synthetic_pe32_plus(sec_offset: u32, sec_size: u32) -> Vec<u8> {
        let mut pe = vec![0u8; 512];
        pe[0..2].copy_from_slice(b"MZ");
        pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        // SizeOfOptionalHeader at e_lfanew + 20 = 240
        pe[0x80 + 20..0x80 + 22].copy_from_slice(&240u16.to_le_bytes());
        let opt = 0x80 + 24;
        pe[opt..opt + 2].copy_from_slice(&PE32_PLUS_MAGIC.to_le_bytes());
        // NumberOfRvaAndSizes at opt + 108 = 16
        pe[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        // IMAGE_DIRECTORY_ENTRY_SECURITY (index 4) at opt + 112 + 32
        let sec = opt + 112 + IMAGE_DIRECTORY_ENTRY_SECURITY * 8;
        pe[sec..sec + 4].copy_from_slice(&sec_offset.to_le_bytes());
        pe[sec + 4..sec + 8].copy_from_slice(&sec_size.to_le_bytes());
        pe
    }

    #[test]
    fn footer_roundtrip_and_crc_tamper_detection() {
        let digest = [0xABu8; 32];
        let footer = ContainerFooter::new(FLAG_HAS_UPDATER, 512, 1024, digest);
        let mut bytes = footer.to_bytes();
        let decoded = ContainerFooter::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, footer);

        bytes[20] ^= 0xFF;
        assert!(ContainerFooter::from_bytes(&bytes).is_err());
    }

    #[test]
    fn inspect_skips_authenticode_certificate_table() {
        let dir = tempfile::tempdir().unwrap();
        let stub_path = dir.path().join("stub.exe");
        let payload_path = dir.path().join("payload.zst");
        let packed_path = dir.path().join("setup.exe");

        let stub = make_synthetic_pe32_plus(0, 0);
        let payload = b"hello-tinpack-compressed-payload";
        fs::write(&stub_path, &stub).unwrap();
        fs::write(&payload_path, payload).unwrap();

        let footer = pack_single_exe(&stub_path, &payload_path, &packed_path, 0).unwrap();
        let mut signed_bytes = fs::read(&packed_path).unwrap();
        let sig_offset = u32::try_from(signed_bytes.len()).unwrap();
        let fake_sig = vec![0xDEu8; 256];
        let sig_size = u32::try_from(fake_sig.len()).unwrap();
        // Patch PE security directory to point at appended certificate table
        let sec = 0x80 + 24 + 112 + IMAGE_DIRECTORY_ENTRY_SECURITY * 8;
        signed_bytes[sec..sec + 4].copy_from_slice(&sig_offset.to_le_bytes());
        signed_bytes[sec + 4..sec + 8].copy_from_slice(&sig_size.to_le_bytes());
        signed_bytes.extend_from_slice(&fake_sig);

        let signed_path = dir.path().join("setup-signed.exe");
        fs::write(&signed_path, &signed_bytes).unwrap();

        let mut cursor = Cursor::new(&signed_bytes);
        let layout = find_effective_eof(&mut cursor).unwrap();
        assert!(layout.has_authenticode());
        assert_eq!(layout.effective_eof, u64::from(sig_offset));

        match inspect_container(&signed_path).unwrap() {
            ContainerKind::Packed {
                footer: read_footer,
                has_authenticode,
            } => {
                assert!(has_authenticode);
                assert_eq!(read_footer, footer);
                verify_payload_sha256(&signed_path, &read_footer).unwrap();
            }
            ContainerKind::Standalone => panic!("expected packed container"),
        }

        // Tamper one payload byte and ensure SHA-256 verification catches it
        signed_bytes[stub.len() + 2] ^= 0x01;
        let tampered_path = dir.path().join("setup-tampered.exe");
        fs::write(&tampered_path, &signed_bytes).unwrap();
        assert!(verify_payload_sha256(&tampered_path, &footer).is_err());
    }
}
