//! KeePass 2.x XML database model, streaming protected-field parser/serializer,
//! and bidirectional mapping to FerriVault's [`VaultSnapshot`], [`CipherView`], and [`FolderView`].

use std::collections::HashMap;
use std::io::Cursor;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::error::AppError;
use crate::keepass::stream_cipher::InnerStreamCipher;
use crate::models::{
    cipher::{
        CardView, CipherView, CustomFieldView, IdentityView, LoginUriView, LoginView,
        PasswordHistoryView,
    },
    folder::FolderView,
};
use crate::state::VaultSnapshot;

/// A single `<String><Key>...</Key><Value ...>...</Value></String>` entry field.
#[derive(Debug, Clone, Default)]
pub struct KeePassField {
    pub key: String,
    pub value: String,
    pub protected: bool,
}

impl Drop for KeePassField {
    fn drop(&mut self) {
        if self.protected {
            self.value.zeroize();
        }
    }
}

/// A KeePass `<Entry>` (used both for live items and `<History>` snapshots).
#[derive(Debug, Clone, Default)]
pub struct KeePassEntry {
    pub uuid: String,
    pub icon_id: String,
    pub tags: String,
    pub fields: Vec<KeePassField>,
    pub creation_time: String,
    pub last_modification_time: String,
    pub history: Vec<KeePassEntry>,
    pub extra_xml_preserved: Vec<String>,
}

impl KeePassEntry {
    fn new_with_uuid() -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            uuid: new_kdbx_uuid_b64(),
            icon_id: "0".to_string(),
            tags: String::new(),
            fields: Vec::new(),
            creation_time: now.clone(),
            last_modification_time: now,
            history: Vec::new(),
            extra_xml_preserved: Vec::new(),
        }
    }

    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| f.value.as_str())
    }

    fn set_field(&mut self, key: &str, value: Option<&str>, protected: bool) {
        self.fields.retain(|f| f.key != key);
        if let Some(val) = value {
            if !val.is_empty() {
                self.fields.push(KeePassField {
                    key: key.to_string(),
                    value: val.to_string(),
                    protected,
                });
            }
        }
    }
}

/// A KeePass `<Group>` (folder / category / recycle bin).
#[derive(Debug, Clone, Default)]
pub struct KeePassGroup {
    pub uuid: String,
    pub name: String,
    pub notes: String,
    pub icon_id: String,
    pub creation_time: String,
    pub last_modification_time: String,
    pub entries: Vec<KeePassEntry>,
    pub groups: Vec<KeePassGroup>,
}

/// Binary attachment stored in KDBX3 `<Meta><Binaries>` or KDBX4 InnerHeader.
#[derive(Debug, Clone)]
pub struct KeePassBinary {
    pub id: String,
    pub compressed: bool,
    pub data: Vec<u8>,
}

/// Top-level `<Meta>` metadata of a KeePass database.
#[derive(Debug, Clone, Default)]
pub struct KeePassMeta {
    pub generator: String,
    pub database_name: String,
    pub database_description: String,
    pub recycle_bin_enabled: bool,
    pub recycle_bin_uuid: String,
    pub xml_binaries: Vec<KeePassBinary>,
}

/// In-memory representation of a decrypted KeePass XML database.
#[derive(Debug, Clone)]
pub struct KeePassDatabase {
    pub meta: KeePassMeta,
    pub root: KeePassGroup,
    pub inner_binaries: Vec<KeePassBinary>,
}

/// Generates a 16-byte random UUID encoded in Base64 (standard KeePass XML UUID format).
pub fn new_kdbx_uuid_b64() -> String {
    let id = Uuid::new_v4();
    B64.encode(id.as_bytes())
}

impl KeePassDatabase {
    /// Creates an empty KeePass database with a Root group and Recycle Bin.
    pub fn new_empty(database_name: &str) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        let recycle_uuid = new_kdbx_uuid_b64();
        let root_uuid = new_kdbx_uuid_b64();

        let recycle_group = KeePassGroup {
            uuid: recycle_uuid.clone(),
            name: "Recycle Bin".to_string(),
            notes: String::new(),
            icon_id: "43".to_string(),
            creation_time: now.clone(),
            last_modification_time: now.clone(),
            entries: Vec::new(),
            groups: Vec::new(),
        };

        let root = KeePassGroup {
            uuid: root_uuid,
            name: database_name.to_string(),
            notes: String::new(),
            icon_id: "48".to_string(),
            creation_time: now.clone(),
            last_modification_time: now,
            entries: Vec::new(),
            groups: vec![recycle_group],
        };

        Self {
            meta: KeePassMeta {
                generator: "FerriVault".to_string(),
                database_name: database_name.to_string(),
                database_description: "Managed by FerriVault".to_string(),
                recycle_bin_enabled: true,
                recycle_bin_uuid: recycle_uuid,
                xml_binaries: Vec::new(),
            },
            root,
            inner_binaries: Vec::new(),
        }
    }

    /// Parses KDBX inner XML bytes while decrypting `<Value Protected="True">` elements
    /// in strict document order using `inner_cipher`.
    pub fn from_xml_bytes(
        xml_bytes: &[u8],
        inner_cipher: &mut InnerStreamCipher,
        inner_binaries: Vec<KeePassBinary>,
    ) -> Result<Self, AppError> {
        let xml_str = std::str::from_utf8(xml_bytes)
            .map_err(|err| AppError::Crypto(format!("KeePass XML is not valid UTF-8: {err}")))?;
        let mut reader = Reader::from_str(xml_str);
        reader.config_mut().trim_text(false);

        let mut meta = KeePassMeta::default();
        let mut root_group: Option<KeePassGroup> = None;
        let mut path: Vec<String> = Vec::new();
        let mut group_stack: Vec<KeePassGroup> = Vec::new();
        let mut entry_stack: Vec<KeePassEntry> = Vec::new();
        let mut current_field: Option<KeePassField> = None;
        let mut current_text = String::new();
        let mut current_binary_id = String::new();
        let mut current_binary_compressed = false;

        loop {
            match reader.read_event() {
                Ok(Event::Start(ref e)) => {
                    let tag = e.name().as_ref().to_string();
                    path.push(tag.clone());
                    current_text.clear();

                    match tag.as_str() {
                        "Group" => {
                            group_stack.push(KeePassGroup::default());
                        }
                        "Entry" => {
                            entry_stack.push(KeePassEntry::default());
                        }
                        "String" if !entry_stack.is_empty() => {
                            current_field = Some(KeePassField::default());
                        }
                        "Value" if current_field.is_some() => {
                            let is_protected = e.attributes().flatten().any(|attr| {
                                attr.key.as_ref() == "Protected"
                                    && attr.value.as_ref().eq_ignore_ascii_case("true")
                            });
                            if let Some(f) = current_field.as_mut() {
                                f.protected = is_protected;
                            }
                        }
                        "Binary" if path.iter().any(|p| p == "Meta") => {
                            current_binary_id.clear();
                            current_binary_compressed = false;
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == "ID" {
                                    current_binary_id = attr.value.as_ref().to_string();
                                } else if attr.key.as_ref() == "Compressed" {
                                    current_binary_compressed =
                                        attr.value.as_ref().eq_ignore_ascii_case("true");
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Event::Empty(ref e)) => {
                    if e.name().as_ref() == "Value" {
                        if let Some(f) = current_field.as_mut() {
                            f.protected = e.attributes().flatten().any(|attr| {
                                attr.key.as_ref() == "Protected"
                                    && attr.value.as_ref().eq_ignore_ascii_case("true")
                            });
                            f.value.clear();
                        }
                    }
                }
                Ok(Event::Text(ref e)) => {
                    let txt = quick_xml::escape::unescape(e.as_ref())
                        .map_err(|err| AppError::Crypto(format!("Invalid XML text: {err}")))?;
                    current_text.push_str(&txt);
                }
                Ok(Event::CData(ref e)) => {
                    current_text.push_str(e.as_ref());
                }
                Ok(Event::End(ref e)) => {
                    let tag = e.name().as_ref().to_string();
                    let in_meta = path.iter().any(|p| p == "Meta");

                    if let Some(field) = current_field.as_mut() {
                        match tag.as_str() {
                            "Key" => field.key = current_text.clone(),
                            "Value" => {
                                if field.protected && !current_text.is_empty() {
                                    let mut raw =
                                        B64.decode(current_text.trim()).map_err(|err| {
                                            AppError::Crypto(format!(
                                            "Invalid base64 in protected KeePass field '{}': {err}",
                                            field.key
                                        ))
                                        })?;
                                    inner_cipher.apply_keystream(&mut raw);
                                    field.value = String::from_utf8(raw).map_err(|err| {
                                        AppError::Crypto(format!(
                                            "Invalid UTF-8 in protected KeePass field '{}': {err}",
                                            field.key
                                        ))
                                    })?;
                                } else {
                                    field.value = current_text.clone();
                                }
                            }
                            "String" => {
                                if let Some(completed) = current_field.take() {
                                    if let Some(entry) = entry_stack.last_mut() {
                                        entry.fields.push(completed);
                                    }
                                }
                            }
                            _ => {}
                        }
                    } else if !entry_stack.is_empty() {
                        let is_in_history = path.iter().filter(|p| *p == "Entry").count() > 1;
                        if let Some(entry) = entry_stack.last_mut() {
                            match tag.as_str() {
                                "UUID" => entry.uuid = current_text.clone(),
                                "IconID" => entry.icon_id = current_text.clone(),
                                "Tags" => entry.tags = current_text.clone(),
                                "CreationTime" => entry.creation_time = current_text.clone(),
                                "LastModificationTime" => {
                                    entry.last_modification_time = current_text.clone()
                                }
                                "Entry" => {
                                    if let Some(done_entry) = entry_stack.pop() {
                                        if is_in_history {
                                            if let Some(parent_entry) = entry_stack.last_mut() {
                                                parent_entry.history.push(done_entry);
                                            }
                                        } else if let Some(group) = group_stack.last_mut() {
                                            group.entries.push(done_entry);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    } else if !group_stack.is_empty() {
                        if let Some(group) = group_stack.last_mut() {
                            match tag.as_str() {
                                "UUID" => group.uuid = current_text.clone(),
                                "Name" => group.name = current_text.clone(),
                                "Notes" => group.notes = current_text.clone(),
                                "IconID" => group.icon_id = current_text.clone(),
                                "CreationTime" => group.creation_time = current_text.clone(),
                                "LastModificationTime" => {
                                    group.last_modification_time = current_text.clone()
                                }
                                "Group" => {
                                    if let Some(done_group) = group_stack.pop() {
                                        if let Some(parent_group) = group_stack.last_mut() {
                                            parent_group.groups.push(done_group);
                                        } else {
                                            root_group = Some(done_group);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    } else if in_meta {
                        match tag.as_str() {
                            "Generator" => meta.generator = current_text.clone(),
                            "DatabaseName" => meta.database_name = current_text.clone(),
                            "DatabaseDescription" => {
                                meta.database_description = current_text.clone()
                            }
                            "RecycleBinEnabled" => {
                                meta.recycle_bin_enabled =
                                    current_text.trim().eq_ignore_ascii_case("true")
                            }
                            "RecycleBinUUID" => meta.recycle_bin_uuid = current_text.clone(),
                            "Binary" => {
                                if let Ok(data) = B64.decode(current_text.trim()) {
                                    meta.xml_binaries.push(KeePassBinary {
                                        id: current_binary_id.clone(),
                                        compressed: current_binary_compressed,
                                        data,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }

                    current_text.clear();
                    path.pop();
                }
                Ok(Event::Eof) => break,
                Err(err) => {
                    return Err(AppError::Crypto(format!("Malformed KeePass XML: {err}")));
                }
                _ => {}
            }
        }

        let root = root_group.unwrap_or_else(|| KeePassGroup {
            uuid: new_kdbx_uuid_b64(),
            name: if meta.database_name.is_empty() {
                "Root".to_string()
            } else {
                meta.database_name.clone()
            },
            ..Default::default()
        });

        Ok(Self {
            meta,
            root,
            inner_binaries,
        })
    }

    /// Serializes the KeePass database back into UTF-8 XML while encrypting
    /// `<Value Protected="True">` fields in strict document order using `inner_cipher`.
    pub fn to_xml_bytes(&self, inner_cipher: &mut InnerStreamCipher) -> Result<Vec<u8>, AppError> {
        let mut writer = Writer::new(Cursor::new(Vec::new()));
        writer
            .write_event(Event::Decl(BytesDecl::new(
                "1.0",
                Some("utf-8"),
                Some("yes"),
            )))
            .map_err(|e| AppError::Internal(format!("XML write error: {e}")))?;

        write_start(&mut writer, "KeePassFile")?;
        write_start(&mut writer, "Meta")?;
        write_text_elem(
            &mut writer,
            "Generator",
            if self.meta.generator.is_empty() {
                "FerriVault"
            } else {
                &self.meta.generator
            },
        )?;
        write_text_elem(&mut writer, "DatabaseName", &self.meta.database_name)?;
        write_text_elem(
            &mut writer,
            "DatabaseDescription",
            &self.meta.database_description,
        )?;
        write_text_elem(
            &mut writer,
            "RecycleBinEnabled",
            if self.meta.recycle_bin_enabled {
                "True"
            } else {
                "False"
            },
        )?;
        write_text_elem(&mut writer, "RecycleBinUUID", &self.meta.recycle_bin_uuid)?;
        write_end(&mut writer, "Meta")?;

        write_start(&mut writer, "Root")?;
        write_group(&mut writer, &self.root, inner_cipher)?;
        write_end(&mut writer, "Root")?;
        write_end(&mut writer, "KeePassFile")?;

        Ok(writer.into_inner().into_inner())
    }

    /// Converts the KeePass database into FerriVault's [`VaultSnapshot`].
    pub fn to_vault_snapshot(&self, kdbx_path: &str) -> VaultSnapshot {
        let mut folders = Vec::new();
        let mut ciphers = Vec::new();
        let recycle_uuid = self.meta.recycle_bin_uuid.as_str();

        // Root entries belong to no folder (`folder_id: None`).
        for entry in &self.root.entries {
            ciphers.push(entry_to_cipher_view(entry, None, false));
        }

        // Direct & nested groups become FolderView entries; RecycleBin entries get `deleted_date`.
        for group in &self.root.groups {
            let is_recycle = !recycle_uuid.is_empty() && group.uuid == recycle_uuid;
            collect_group_items(group, is_recycle, &mut folders, &mut ciphers);
        }

        folders.sort_by_key(|f| f.name.to_lowercase());
        ciphers.sort_by_key(|c| c.name.to_lowercase());

        VaultSnapshot {
            email: if self.meta.database_name.trim().is_empty() {
                "KeePass".to_string()
            } else {
                self.meta.database_name.clone()
            },
            server_url: kdbx_path.to_string(),
            ciphers,
            folders,
            organizations: Vec::new(),
            collections: Vec::new(),
        }
    }

    /// Inserts or updates a [`CipherView`] in the KeePass database.
    pub fn upsert_cipher(&mut self, mut cipher: CipherView) -> Result<CipherView, AppError> {
        let now = chrono::Utc::now().to_rfc3339();
        if cipher.id.trim().is_empty() {
            cipher.id = new_kdbx_uuid_b64();
        }
        cipher.revision_date = Some(now.clone());

        let existing = take_entry_by_uuid(&mut self.root, &cipher.id);
        let mut entry = existing.unwrap_or_else(|| {
            let mut fresh = KeePassEntry::new_with_uuid();
            fresh.uuid = cipher.id.clone();
            fresh
        });

        // Push previous state to KeePass <History> if password changed.
        if cipher.r#type == 1 {
            let old_pw = entry.field("Password").unwrap_or("").to_string();
            let new_pw = cipher
                .login
                .as_ref()
                .and_then(|l| l.password.as_deref())
                .unwrap_or("");
            if !old_pw.is_empty() && old_pw != new_pw {
                let mut hist_snapshot = entry.clone();
                hist_snapshot.history.clear();
                entry.history.insert(0, hist_snapshot);
                entry.history.truncate(10);
            }
        }

        apply_cipher_view_to_entry(&cipher, &mut entry, &now);

        let target_folder = cipher.folder_id.as_deref().filter(|s| !s.is_empty());
        if let Some(folder_id) = target_folder {
            if let Some(group) = find_group_mut(&mut self.root, folder_id) {
                group.entries.push(entry);
            } else {
                self.root.entries.push(entry);
            }
        } else {
            self.root.entries.push(entry);
        }

        Ok(cipher)
    }

    /// Moves a cipher entry into the KeePass Recycle Bin (soft delete).
    pub fn soft_delete_cipher(&mut self, id: &str) -> Result<(), AppError> {
        let Some(mut entry) = take_entry_by_uuid(&mut self.root, id) else {
            return Err(AppError::Validation(
                "Item not found in KeePass database".into(),
            ));
        };
        entry.last_modification_time = chrono::Utc::now().to_rfc3339();
        let recycle_uuid = self.ensure_recycle_bin();
        if let Some(bin) = find_group_mut(&mut self.root, &recycle_uuid) {
            bin.entries.push(entry);
        } else {
            self.root.entries.push(entry);
        }
        Ok(())
    }

    /// Restores a cipher entry from the KeePass Recycle Bin back to the Root group.
    pub fn restore_cipher(&mut self, id: &str) -> Result<(), AppError> {
        let Some(mut entry) = take_entry_by_uuid(&mut self.root, id) else {
            return Err(AppError::Validation(
                "Item not found in KeePass database".into(),
            ));
        };
        entry.last_modification_time = chrono::Utc::now().to_rfc3339();
        self.root.entries.push(entry);
        Ok(())
    }

    /// Permanently deletes a cipher entry from the KeePass database.
    pub fn permanent_delete_cipher(&mut self, id: &str) -> Result<(), AppError> {
        if take_entry_by_uuid(&mut self.root, id).is_none() {
            return Err(AppError::Validation(
                "Item not found in KeePass database".into(),
            ));
        }
        Ok(())
    }

    /// Creates or renames a KeePass group (folder).
    pub fn upsert_folder(&mut self, id: Option<&str>, name: &str) -> Result<FolderView, AppError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Folder name is required".into()));
        }
        let now = chrono::Utc::now().to_rfc3339();

        if let Some(existing_id) = id.filter(|s| !s.trim().is_empty()) {
            if let Some(group) = find_group_mut(&mut self.root, existing_id) {
                group.name = trimmed.to_string();
                group.last_modification_time = now.clone();
                return Ok(FolderView {
                    id: group.uuid.clone(),
                    name: group.name.clone(),
                    revision_date: Some(now),
                });
            }
            return Err(AppError::Validation("Folder not found".into()));
        }

        let new_uuid = new_kdbx_uuid_b64();
        let group = KeePassGroup {
            uuid: new_uuid.clone(),
            name: trimmed.to_string(),
            notes: String::new(),
            icon_id: "48".to_string(),
            creation_time: now.clone(),
            last_modification_time: now.clone(),
            entries: Vec::new(),
            groups: Vec::new(),
        };
        self.root.groups.push(group);

        Ok(FolderView {
            id: new_uuid,
            name: trimmed.to_string(),
            revision_date: Some(now),
        })
    }

    /// Deletes a KeePass group (folder), moving its entries into the Root group.
    pub fn delete_folder(&mut self, id: &str) -> Result<(), AppError> {
        if let Some(removed) = take_group_by_uuid(&mut self.root, id) {
            self.root.entries.extend(removed.entries);
            for sub in removed.groups {
                self.root.groups.push(sub);
            }
            Ok(())
        } else {
            Err(AppError::Validation("Folder not found".into()))
        }
    }

    fn ensure_recycle_bin(&mut self) -> String {
        self.meta.recycle_bin_enabled = true;
        if !self.meta.recycle_bin_uuid.is_empty()
            && find_group_mut(&mut self.root, &self.meta.recycle_bin_uuid).is_some()
        {
            return self.meta.recycle_bin_uuid.clone();
        }

        let uuid = new_kdbx_uuid_b64();
        let now = chrono::Utc::now().to_rfc3339();
        self.meta.recycle_bin_uuid = uuid.clone();
        self.root.groups.push(KeePassGroup {
            uuid: uuid.clone(),
            name: "Recycle Bin".to_string(),
            notes: String::new(),
            icon_id: "43".to_string(),
            creation_time: now.clone(),
            last_modification_time: now,
            entries: Vec::new(),
            groups: Vec::new(),
        });
        uuid
    }
}

fn collect_group_items(
    group: &KeePassGroup,
    in_recycle_bin: bool,
    folders: &mut Vec<FolderView>,
    ciphers: &mut Vec<CipherView>,
) {
    if !in_recycle_bin {
        folders.push(FolderView {
            id: group.uuid.clone(),
            name: if group.name.trim().is_empty() {
                "Unnamed Folder".to_string()
            } else {
                group.name.clone()
            },
            revision_date: (!group.last_modification_time.is_empty())
                .then(|| group.last_modification_time.clone()),
        });
    }

    let folder_id = (!in_recycle_bin).then(|| group.uuid.clone());
    for entry in &group.entries {
        ciphers.push(entry_to_cipher_view(
            entry,
            folder_id.as_deref(),
            in_recycle_bin,
        ));
    }

    for sub in &group.groups {
        collect_group_items(sub, in_recycle_bin, folders, ciphers);
    }
}

fn entry_to_cipher_view(
    entry: &KeePassEntry,
    folder_id: Option<&str>,
    in_recycle_bin: bool,
) -> CipherView {
    let title = entry
        .field("Title")
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled")
        .to_string();
    let notes = entry
        .field("Notes")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let username = entry
        .field("UserName")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let password = entry
        .field("Password")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let url = entry
        .field("URL")
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let totp = entry
        .field("otp")
        .or_else(|| entry.field("TOTP Seed"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let explicit_type = entry
        .field("FerriVaultType")
        .and_then(|s| s.parse::<u8>().ok());
    let cipher_type = explicit_type.unwrap_or_else(|| {
        if username.is_some() || password.is_some() || url.is_some() || totp.is_some() {
            1
        } else {
            2
        }
    });

    let favorite = entry
        .tags
        .split([',', ';', ' '])
        .any(|t| t.trim().eq_ignore_ascii_case("favorite"));

    let login = (cipher_type == 1).then(|| LoginView {
        username,
        password,
        totp,
        uris: url
            .into_iter()
            .map(|u| LoginUriView {
                uri: u,
                r#match: None,
            })
            .collect(),
    });

    let card = (cipher_type == 3).then(|| CardView {
        cardholder_name: entry.field("FerriVaultCardholderName").map(str::to_string),
        brand: entry.field("FerriVaultCardBrand").map(str::to_string),
        number: entry.field("FerriVaultCardNumber").map(str::to_string),
        exp_month: entry.field("FerriVaultCardExpMonth").map(str::to_string),
        exp_year: entry.field("FerriVaultCardExpYear").map(str::to_string),
        code: entry.field("FerriVaultCardCode").map(str::to_string),
    });

    let identity = (cipher_type == 4).then(|| IdentityView {
        title: entry.field("FerriVaultIdTitle").map(str::to_string),
        first_name: entry.field("FerriVaultIdFirstName").map(str::to_string),
        middle_name: entry.field("FerriVaultIdMiddleName").map(str::to_string),
        last_name: entry.field("FerriVaultIdLastName").map(str::to_string),
        username: entry.field("FerriVaultIdUsername").map(str::to_string),
        company: entry.field("FerriVaultIdCompany").map(str::to_string),
        email: entry.field("FerriVaultIdEmail").map(str::to_string),
        phone: entry.field("FerriVaultIdPhone").map(str::to_string),
        ssn: entry.field("FerriVaultIdSsn").map(str::to_string),
        passport_number: entry.field("FerriVaultIdPassport").map(str::to_string),
        license_number: entry.field("FerriVaultIdLicense").map(str::to_string),
        address1: entry.field("FerriVaultIdAddress1").map(str::to_string),
        address2: entry.field("FerriVaultIdAddress2").map(str::to_string),
        city: entry.field("FerriVaultIdCity").map(str::to_string),
        state: entry.field("FerriVaultIdState").map(str::to_string),
        postal_code: entry.field("FerriVaultIdPostalCode").map(str::to_string),
        country: entry.field("FerriVaultIdCountry").map(str::to_string),
    });

    let fields = entry
        .fields
        .iter()
        .filter(|f| {
            !matches!(
                f.key.as_str(),
                "Title" | "Notes" | "UserName" | "Password" | "URL" | "otp" | "TOTP Seed"
            ) && !f.key.starts_with("FerriVault")
        })
        .map(|f| CustomFieldView {
            name: f.key.clone(),
            value: f.value.clone(),
            r#type: if f.protected { 1 } else { 0 },
        })
        .collect();

    let password_history = entry
        .history
        .iter()
        .filter_map(|h| {
            let pw = h.field("Password")?.to_string();
            Some(PasswordHistoryView {
                password: pw,
                last_used_date: h.last_modification_time.clone(),
            })
        })
        .collect();

    CipherView {
        id: entry.uuid.clone(),
        organization_id: None,
        folder_id: folder_id.map(str::to_string),
        collection_ids: Vec::new(),
        r#type: cipher_type,
        name: title,
        notes,
        favorite,
        login,
        card,
        identity,
        fields,
        password_history,
        creation_date: (!entry.creation_time.is_empty()).then(|| entry.creation_time.clone()),
        revision_date: (!entry.last_modification_time.is_empty())
            .then(|| entry.last_modification_time.clone()),
        deleted_date: in_recycle_bin.then(|| {
            if entry.last_modification_time.is_empty() {
                chrono::Utc::now().to_rfc3339()
            } else {
                entry.last_modification_time.clone()
            }
        }),
    }
}

fn apply_cipher_view_to_entry(cipher: &CipherView, entry: &mut KeePassEntry, now: &str) {
    entry.last_modification_time = now.to_string();
    if entry.creation_time.is_empty() {
        entry.creation_time = now.to_string();
    }

    // Manage "favorite" tag cleanly.
    let mut tags: Vec<String> = entry
        .tags
        .split([',', ';'])
        .map(str::trim)
        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("favorite"))
        .map(str::to_string)
        .collect();
    if cipher.favorite {
        tags.push("favorite".to_string());
    }
    entry.tags = tags.join(", ");

    // Clear managed fields before re-applying.
    entry
        .fields
        .retain(|f| !f.key.starts_with("FerriVault") && f.key != "Title" && f.key != "Notes");

    entry.set_field("Title", Some(&cipher.name), false);
    entry.set_field("Notes", cipher.notes.as_deref(), false);

    if cipher.r#type != 1 {
        entry.set_field("FerriVaultType", Some(&cipher.r#type.to_string()), false);
    }

    if let Some(login) = &cipher.login {
        entry.set_field("UserName", login.username.as_deref(), false);
        entry.set_field("Password", login.password.as_deref(), true);
        let first_uri = login
            .uris
            .first()
            .map(|u| u.uri.as_str())
            .filter(|s| !s.is_empty());
        entry.set_field("URL", first_uri, false);
        entry.set_field("otp", login.totp.as_deref(), true);
    } else {
        entry.set_field("UserName", None, false);
        entry.set_field("Password", None, true);
        entry.set_field("URL", None, false);
        entry.set_field("otp", None, true);
    }

    if let Some(card) = &cipher.card {
        entry.set_field(
            "FerriVaultCardholderName",
            card.cardholder_name.as_deref(),
            false,
        );
        entry.set_field("FerriVaultCardBrand", card.brand.as_deref(), false);
        entry.set_field("FerriVaultCardNumber", card.number.as_deref(), true);
        entry.set_field("FerriVaultCardExpMonth", card.exp_month.as_deref(), false);
        entry.set_field("FerriVaultCardExpYear", card.exp_year.as_deref(), false);
        entry.set_field("FerriVaultCardCode", card.code.as_deref(), true);
    }

    if let Some(id) = &cipher.identity {
        entry.set_field("FerriVaultIdTitle", id.title.as_deref(), false);
        entry.set_field("FerriVaultIdFirstName", id.first_name.as_deref(), false);
        entry.set_field("FerriVaultIdMiddleName", id.middle_name.as_deref(), false);
        entry.set_field("FerriVaultIdLastName", id.last_name.as_deref(), false);
        entry.set_field("FerriVaultIdUsername", id.username.as_deref(), false);
        entry.set_field("FerriVaultIdCompany", id.company.as_deref(), false);
        entry.set_field("FerriVaultIdEmail", id.email.as_deref(), false);
        entry.set_field("FerriVaultIdPhone", id.phone.as_deref(), false);
        entry.set_field("FerriVaultIdSsn", id.ssn.as_deref(), true);
        entry.set_field("FerriVaultIdPassport", id.passport_number.as_deref(), true);
        entry.set_field("FerriVaultIdLicense", id.license_number.as_deref(), false);
        entry.set_field("FerriVaultIdAddress1", id.address1.as_deref(), false);
        entry.set_field("FerriVaultIdAddress2", id.address2.as_deref(), false);
        entry.set_field("FerriVaultIdCity", id.city.as_deref(), false);
        entry.set_field("FerriVaultIdState", id.state.as_deref(), false);
        entry.set_field("FerriVaultIdPostalCode", id.postal_code.as_deref(), false);
        entry.set_field("FerriVaultIdCountry", id.country.as_deref(), false);
    }

    // Update custom fields cleanly while preserving non-FerriVault ordering.
    let mut existing_custom: HashMap<String, KeePassField> = HashMap::new();
    for f in &cipher.fields {
        existing_custom.insert(
            f.name.clone(),
            KeePassField {
                key: f.name.clone(),
                value: f.value.clone(),
                protected: f.r#type == 1,
            },
        );
    }
    entry.fields.retain(|f| {
        matches!(
            f.key.as_str(),
            "Title" | "Notes" | "UserName" | "Password" | "URL" | "otp" | "TOTP Seed"
        ) || f.key.starts_with("FerriVault")
    });
    for f in &cipher.fields {
        if let Some(cf) = existing_custom.remove(&f.name) {
            entry.fields.push(cf);
        }
    }
}

fn find_group_mut<'a>(group: &'a mut KeePassGroup, uuid: &str) -> Option<&'a mut KeePassGroup> {
    if group.uuid == uuid {
        return Some(group);
    }
    for sub in &mut group.groups {
        if let Some(found) = find_group_mut(sub, uuid) {
            return Some(found);
        }
    }
    None
}

fn take_entry_by_uuid(group: &mut KeePassGroup, uuid: &str) -> Option<KeePassEntry> {
    if let Some(pos) = group.entries.iter().position(|e| e.uuid == uuid) {
        return Some(group.entries.remove(pos));
    }
    for sub in &mut group.groups {
        if let Some(found) = take_entry_by_uuid(sub, uuid) {
            return Some(found);
        }
    }
    None
}

fn take_group_by_uuid(group: &mut KeePassGroup, uuid: &str) -> Option<KeePassGroup> {
    if let Some(pos) = group.groups.iter().position(|g| g.uuid == uuid) {
        return Some(group.groups.remove(pos));
    }
    for sub in &mut group.groups {
        if let Some(found) = take_group_by_uuid(sub, uuid) {
            return Some(found);
        }
    }
    None
}

fn write_start(writer: &mut Writer<Cursor<Vec<u8>>>, tag: &str) -> Result<(), AppError> {
    writer
        .write_event(Event::Start(BytesStart::new(tag)))
        .map_err(|e| AppError::Internal(format!("XML write error: {e}")))
}

fn write_end(writer: &mut Writer<Cursor<Vec<u8>>>, tag: &str) -> Result<(), AppError> {
    writer
        .write_event(Event::End(BytesEnd::new(tag)))
        .map_err(|e| AppError::Internal(format!("XML write error: {e}")))
}

fn write_text_elem(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    tag: &str,
    text: &str,
) -> Result<(), AppError> {
    write_start(writer, tag)?;
    if !text.is_empty() {
        writer
            .write_event(Event::Text(BytesText::new(text)))
            .map_err(|e| AppError::Internal(format!("XML write error: {e}")))?;
    }
    write_end(writer, tag)
}

fn write_group(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    group: &KeePassGroup,
    inner_cipher: &mut InnerStreamCipher,
) -> Result<(), AppError> {
    write_start(writer, "Group")?;
    write_text_elem(writer, "UUID", &group.uuid)?;
    write_text_elem(writer, "Name", &group.name)?;
    write_text_elem(writer, "Notes", &group.notes)?;
    write_text_elem(
        writer,
        "IconID",
        if group.icon_id.is_empty() {
            "48"
        } else {
            &group.icon_id
        },
    )?;
    if !group.creation_time.is_empty() || !group.last_modification_time.is_empty() {
        write_start(writer, "Times")?;
        if !group.creation_time.is_empty() {
            write_text_elem(writer, "CreationTime", &group.creation_time)?;
        }
        if !group.last_modification_time.is_empty() {
            write_text_elem(
                writer,
                "LastModificationTime",
                &group.last_modification_time,
            )?;
        }
        write_end(writer, "Times")?;
    }

    for entry in &group.entries {
        write_entry(writer, entry, inner_cipher)?;
    }
    for sub in &group.groups {
        write_group(writer, sub, inner_cipher)?;
    }

    write_end(writer, "Group")
}

fn write_entry(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    entry: &KeePassEntry,
    inner_cipher: &mut InnerStreamCipher,
) -> Result<(), AppError> {
    write_start(writer, "Entry")?;
    write_text_elem(writer, "UUID", &entry.uuid)?;
    write_text_elem(
        writer,
        "IconID",
        if entry.icon_id.is_empty() {
            "0"
        } else {
            &entry.icon_id
        },
    )?;
    if !entry.tags.is_empty() {
        write_text_elem(writer, "Tags", &entry.tags)?;
    }

    if !entry.creation_time.is_empty() || !entry.last_modification_time.is_empty() {
        write_start(writer, "Times")?;
        if !entry.creation_time.is_empty() {
            write_text_elem(writer, "CreationTime", &entry.creation_time)?;
        }
        if !entry.last_modification_time.is_empty() {
            write_text_elem(
                writer,
                "LastModificationTime",
                &entry.last_modification_time,
            )?;
        }
        write_end(writer, "Times")?;
    }

    for field in &entry.fields {
        write_start(writer, "String")?;
        write_text_elem(writer, "Key", &field.key)?;

        let mut val_start = BytesStart::new("Value");
        if field.protected {
            val_start.push_attribute(("Protected", "True"));
        }
        writer
            .write_event(Event::Start(val_start))
            .map_err(|e| AppError::Internal(format!("XML write error: {e}")))?;

        if field.protected && !field.value.is_empty() {
            let mut raw = field.value.as_bytes().to_vec();
            inner_cipher.apply_keystream(&mut raw);
            let encoded = B64.encode(&raw);
            raw.zeroize();
            writer
                .write_event(Event::Text(BytesText::new(&encoded)))
                .map_err(|e| AppError::Internal(format!("XML write error: {e}")))?;
        } else if !field.value.is_empty() {
            writer
                .write_event(Event::Text(BytesText::new(&field.value)))
                .map_err(|e| AppError::Internal(format!("XML write error: {e}")))?;
        }

        write_end(writer, "Value")?;
        write_end(writer, "String")?;
    }

    if !entry.history.is_empty() {
        write_start(writer, "History")?;
        for hist in &entry.history {
            write_entry(writer, hist, inner_cipher)?;
        }
        write_end(writer, "History")?;
    }

    write_end(writer, "Entry")
}
