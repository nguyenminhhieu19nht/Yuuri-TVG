use anyhow::{Context, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::*,
        Storage::FileSystem::*,
    },
    core::HSTRING,
};
use ytvg_core::{Config, Keys};

pub fn dir(portable: bool) -> Result<PathBuf> {
    let path = if portable {
        env::current_exe()?.with_file_name("config")
    } else {
        PathBuf::from(env::var_os("APPDATA").context("Missing AppData")?).join("YuuriTVG")
    };
    fs::create_dir_all(&path)?;
    Ok(path)
}

fn crypt(data: &mut [u8], protect: bool) -> Result<Vec<u8>> {
    let src = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_mut_ptr(),
    };
    let mut dst = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if protect {
            CryptProtectData(
                &src,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )?;
        } else {
            CryptUnprotectData(
                &src,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )?;
        }
        let result = std::slice::from_raw_parts(dst.pbData, dst.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(dst.pbData.cast())));
        Ok(result)
    }
}

fn replace(path: PathBuf, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, bytes)?;
    unsafe {
        MoveFileExW(
            &HSTRING::from(temp.as_path()),
            &HSTRING::from(path.as_path()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )?;
    }
    Ok(())
}
pub fn config(dir: &Path) -> Result<Config> {
    let path = dir.join("config.json");
    if !path.try_exists()? {
        let cfg = Config::default();
        save(dir, &cfg)?;
        return Ok(cfg);
    }
    let mut cfg: Config = serde_json::from_slice(&fs::read(path)?)?;
    cfg.normalize();
    Ok(cfg)
}
pub fn keys(dir: &Path) -> Result<Keys> {
    let path = dir.join("keys.dpapi");
    if !path.try_exists()? {
        return Ok(Keys::new());
    }
    Ok(serde_json::from_slice(&crypt(
        &mut fs::read(path)?,
        false,
    )?)?)
}
#[allow(dead_code)] // The browser binary only reads the desktop credential store.
pub fn save_keys(dir: &Path, keys: &Keys) -> Result<()> {
    replace(
        dir.join("keys.dpapi"),
        &crypt(&mut serde_json::to_vec(keys)?, true)?,
    )
}
pub fn save(dir: &Path, cfg: &Config) -> Result<()> {
    replace(dir.join("config.json"), &serde_json::to_vec_pretty(cfg)?)
}

#[test]
fn private_store_roundtrip() {
    let mut sample = b"synthetic test value".to_vec();
    let mut protected = crypt(&mut sample, true).unwrap();
    assert_ne!(sample, protected);
    assert_eq!(crypt(&mut protected, false).unwrap(), sample);
}
