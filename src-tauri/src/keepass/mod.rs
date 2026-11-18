//! KeePass (`.kdbx`) database support for FerriVault.
//!
//! Provides KDBX 3.1 / 4.x decryption, KDBX 4.0 atomic persistence, keyfile loading,
//! and bidirectional mapping to FerriVault's [`VaultSnapshot`](crate::state::VaultSnapshot).

pub mod kdbx;
pub mod stream_cipher;
pub mod xml;

use std::path::Path;

pub use xml::KeePassDatabase;

use crate::error::AppError;

/// Opens and decrypts an existing `.kdbx` file from disk.
pub fn open_kdbx(
    path: &Path,
    password: &str,
    keyfile_path: Option<&Path>,
) -> Result<KeePassDatabase, AppError> {
    if !path.exists() {
        return Err(AppError::Validation(format!(
            "KeePass database file not found: {}",
            path.display()
        )));
    }
    let bytes = std::fs::read(path)?;
    let keyfile_bytes = match keyfile_path {
        Some(kf) => {
            if !kf.exists() {
                return Err(AppError::Validation(format!(
                    "KeePass keyfile not found: {}",
                    kf.display()
                )));
            }
            Some(std::fs::read(kf)?)
        }
        None => None,
    };

    kdbx::decode_kdbx(&bytes, password, keyfile_bytes.as_deref())
}

/// Creates a brand-new empty `.kdbx` (KDBX 4.0) database on disk and returns it.
pub fn create_kdbx(
    path: &Path,
    password: &str,
    keyfile_path: Option<&Path>,
) -> Result<KeePassDatabase, AppError> {
    let db_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("FerriVault");
    let db = KeePassDatabase::new_empty(db_name);
    save_kdbx(path, &db, password, keyfile_path)?;
    Ok(db)
}

/// Atomically encrypts and saves a [`KeePassDatabase`] as KDBX 4.0 to `path`.
pub fn save_kdbx(
    path: &Path,
    db: &KeePassDatabase,
    password: &str,
    keyfile_path: Option<&Path>,
) -> Result<(), AppError> {
    let keyfile_bytes = match keyfile_path {
        Some(kf) => Some(std::fs::read(kf)?),
        None => None,
    };
    let encoded = kdbx::encode_kdbx4(db, password, keyfile_bytes.as_deref())?;

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let tmp_path = path.with_extension("kdbx.tmp");
    std::fs::write(&tmp_path, &encoded)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
    }
    if std::fs::rename(&tmp_path, path).is_err() {
        std::fs::write(path, &encoded)?;
        let _ = std::fs::remove_file(&tmp_path);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::cipher::{CipherView, LoginUriView, LoginView};

    #[test]
    fn kdbx4_create_upsert_save_and_reopen_roundtrip_should_work() {
        let dir = std::env::temp_dir().join(format!("ferrivault-kdbx-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("test-vault.kdbx");

        let mut db = create_kdbx(&db_path, "CorrectHorseBatteryStaple", None)
            .expect("create_kdbx should succeed");

        let folder = db
            .upsert_folder(None, "Work")
            .expect("upsert_folder should succeed");

        let cipher = CipherView {
            id: String::new(),
            organization_id: None,
            folder_id: Some(folder.id.clone()),
            collection_ids: Vec::new(),
            r#type: 1,
            name: "GitHub".to_string(),
            notes: Some("Main dev account".to_string()),
            favorite: true,
            login: Some(LoginView {
                username: Some("victor@example.com".to_string()),
                password: Some("S3cr3t!Pass#99".to_string()),
                totp: Some("JBSWY3DPEHPK3PXP".to_string()),
                uris: vec![LoginUriView {
                    uri: "https://github.com".to_string(),
                    r#match: None,
                }],
            }),
            card: None,
            identity: None,
            fields: Vec::new(),
            password_history: Vec::new(),
            creation_date: None,
            revision_date: None,
            deleted_date: None,
        };

        let saved_cipher = db
            .upsert_cipher(cipher)
            .expect("upsert_cipher should succeed");
        save_kdbx(&db_path, &db, "CorrectHorseBatteryStaple", None)
            .expect("save_kdbx should succeed");

        // Wrong password must fail
        assert!(open_kdbx(&db_path, "WrongPassword", None).is_err());

        // Reopen with correct password and verify full data
        let mut reopened =
            open_kdbx(&db_path, "CorrectHorseBatteryStaple", None).expect("open_kdbx should pass");
        let snap = reopened.to_vault_snapshot(&db_path.to_string_lossy());
        assert_eq!(snap.folders.len(), 1);
        assert_eq!(snap.folders[0].name, "Work");
        assert_eq!(snap.ciphers.len(), 1);
        let item = &snap.ciphers[0];
        assert_eq!(item.id, saved_cipher.id);
        assert_eq!(item.name, "GitHub");
        assert!(item.favorite);
        assert_eq!(item.folder_id.as_deref(), Some(folder.id.as_str()));
        let login = item.login.as_ref().expect("login present");
        assert_eq!(login.username.as_deref(), Some("victor@example.com"));
        assert_eq!(login.password.as_deref(), Some("S3cr3t!Pass#99"));
        assert_eq!(login.totp.as_deref(), Some("JBSWY3DPEHPK3PXP"));

        // Soft delete -> Trash, then restore
        reopened
            .soft_delete_cipher(&item.id)
            .expect("soft_delete should succeed");
        let snap_trashed = reopened.to_vault_snapshot(&db_path.to_string_lossy());
        assert!(snap_trashed.ciphers[0].deleted_date.is_some());

        reopened
            .restore_cipher(&item.id)
            .expect("restore should succeed");
        let snap_restored = reopened.to_vault_snapshot(&db_path.to_string_lossy());
        assert!(snap_restored.ciphers[0].deleted_date.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
