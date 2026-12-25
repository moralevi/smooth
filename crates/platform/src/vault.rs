//! Files that only this user of Windows can read, on this computer. Windows keeps the key.
use smooth_core::store::write_atomic;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ }
}
/// Take over what Windows has allocated.
unsafe fn taken(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = if b.pbData.is_null() { vec![] } else { std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec() };
        let _ = LocalFree(Some(HLOCAL(b.pbData as _)));
        v
    }
}
pub fn seal(b: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(&blob(b), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
        Ok(taken(out))
    }
}
pub fn open(b: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&blob(b), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
        Ok(taken(out))
    }
}

/// The text of a sealed file. One that is there but cannot be opened is kept as `.bad`, because the
/// next save would replace it.
pub fn read(path: &Path) -> Option<String> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => match open(&b).ok().and_then(|b| String::from_utf8(b).ok()) {
                Some(t) => return Some(t),
                None => break,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    let _ = std::fs::rename(path, path.with_extension("bad"));
    None
}
/// Never falls back to writing it in the open.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic(path, &seal(text.as_bytes()).map_err(std::io::Error::other)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let dir = std::env::temp_dir().join(format!("smooth-vault-{}", std::process::id()));
        let p = dir.join("a.dat");
        let text = "zażółć – something copied";
        assert_eq!(read(&p), None);
        write(&p, text).unwrap();
        let raw = std::fs::read(&p).unwrap();
        assert!(!raw.windows(9).any(|w| w == b"something"));
        assert_eq!(read(&p).as_deref(), Some(text));
        // Damaged: nothing comes back, and the file is set aside.
        std::fs::write(&p, &raw[..raw.len() / 2]).unwrap();
        assert_eq!(read(&p), None);
        assert!(!p.exists() && p.with_extension("bad").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
