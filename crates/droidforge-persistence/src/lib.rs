//! SQLite persistence with versioned schema migrations and a `SecretStore` trait.
//!
//! Security rule: API keys and credentials are NEVER stored in SQLite columns.
//! SQLite stores only a `secret_ref` pointing into the OS credential vault.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use droidforge_domain::{
    AiProviderConfig, AiProviderKind, AppSettings, BuildRecord, BuildStatus, BuildTarget, Device,
    DeviceState, DeviceTransport, Project, ProjectLanguage,
};
use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;
use tracing::{debug, info};
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("database lock poisoned")]
    LockPoisoned,
    #[error("failed to create database directory '{path}': {source}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("secret store error: {0}")]
    SecretStore(String),
}

/// Trait for storing API keys and secrets in an OS credential vault (Keychain, Credential Manager, Secret Service).
pub trait SecretStore: Send + Sync + std::fmt::Debug {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), PersistenceError>;
    fn get_secret(&self, key: &str) -> Result<Option<String>, PersistenceError>;
    fn delete_secret(&self, key: &str) -> Result<(), PersistenceError>;
}

/// OS-native credential vault adapter backed by the `keyring` crate:
/// - Windows Credential Manager
/// - macOS Keychain
/// - Linux Secret Service
#[derive(Debug, Clone)]
pub struct OsKeyringSecretStore {
    service_name: String,
}

impl OsKeyringSecretStore {
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
        }
    }

    pub fn droidforge_default() -> Self {
        Self::new("dev.droidforge.ide")
    }
}

impl SecretStore for OsKeyringSecretStore {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), PersistenceError> {
        let entry = keyring::Entry::new(&self.service_name, key)
            .map_err(|e| PersistenceError::SecretStore(e.to_string()))?;
        entry
            .set_password(value)
            .map_err(|e| PersistenceError::SecretStore(e.to_string()))
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PersistenceError> {
        let entry = keyring::Entry::new(&self.service_name, key)
            .map_err(|e| PersistenceError::SecretStore(e.to_string()))?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(PersistenceError::SecretStore(err.to_string())),
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), PersistenceError> {
        let entry = keyring::Entry::new(&self.service_name, key)
            .map_err(|e| PersistenceError::SecretStore(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(PersistenceError::SecretStore(err.to_string())),
        }
    }
}

/// In-memory secret store for tests and headless environments without a system keyring.
#[derive(Debug, Default, Clone)]
pub struct InMemorySecretStore {
    entries: Arc<Mutex<HashMap<String, String>>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for InMemorySecretStore {
    fn set_secret(&self, key: &str, value: &str) -> Result<(), PersistenceError> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        guard.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PersistenceError> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        Ok(guard.get(key).cloned())
    }

    fn delete_secret(&self, key: &str) -> Result<(), PersistenceError> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        guard.remove(key);
        Ok(())
    }
}

/// Schema migration descriptor.
struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: r#"
CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    root_path TEXT NOT NULL UNIQUE,
    gradle_wrapper_path TEXT,
    language TEXT NOT NULL,
    application_id TEXT,
    is_android_project INTEGER NOT NULL DEFAULT 0,
    last_opened_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS build_history (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    project_name TEXT NOT NULL,
    target TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT NOT NULL,
    duration_ms INTEGER,
    artifact_path TEXT,
    error_summary TEXT,
    FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS device_history (
    serial TEXT PRIMARY KEY,
    last_state TEXT NOT NULL,
    transport TEXT NOT NULL,
    model TEXT,
    manufacturer TEXT,
    product TEXT,
    device_codename TEXT,
    android_version TEXT,
    sdk_level INTEGER,
    last_seen_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    base_url TEXT,
    default_model TEXT NOT NULL,
    secret_ref TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1
);
"#,
    },
    Migration {
        version: 2,
        name: "project_sdk_metadata_and_modules",
        sql: r#"
ALTER TABLE projects ADD COLUMN compile_sdk INTEGER;
ALTER TABLE projects ADD COLUMN min_sdk INTEGER;
ALTER TABLE projects ADD COLUMN target_sdk INTEGER;
ALTER TABLE projects ADD COLUMN modules_json TEXT NOT NULL DEFAULT '[]';
"#,
    },
];

/// Thread-safe SQLite repository backing DroidForge state.
#[derive(Debug, Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Open or create a SQLite database at `path` and run pending migrations.
    pub fn open(path: &Path) -> Result<Self, PersistenceError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| PersistenceError::CreateDir {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.run_migrations()?;
        Ok(db)
    }

    /// Open an isolated in-memory SQLite database for tests.
    pub fn open_in_memory() -> Result<Self, PersistenceError> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.run_migrations()?;
        Ok(db)
    }

    fn run_migrations(&self) -> Result<(), PersistenceError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )?;

        for migration in MIGRATIONS {
            let applied: Option<i64> = conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![migration.version],
                    |row| row.get(0),
                )
                .optional()?;

            if applied.is_none() {
                info!(
                    version = migration.version,
                    name = migration.name,
                    "applying database migration"
                );
                let tx = conn.transaction()?;
                tx.execute_batch(migration.sql)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    params![migration.version, migration.name, Utc::now().to_rfc3339()],
                )?;
                tx.commit()?;
            } else {
                debug!(
                    version = migration.version,
                    name = migration.name,
                    "migration already applied"
                );
            }
        }
        Ok(())
    }

    pub fn upsert_project(&self, project: &Project) -> Result<(), PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO projects (
                id, name, root_path, gradle_wrapper_path, language, application_id,
                compile_sdk, min_sdk, target_sdk, modules_json, is_android_project, last_opened_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(root_path) DO UPDATE SET
                name = excluded.name,
                gradle_wrapper_path = excluded.gradle_wrapper_path,
                language = excluded.language,
                application_id = excluded.application_id,
                compile_sdk = excluded.compile_sdk,
                min_sdk = excluded.min_sdk,
                target_sdk = excluded.target_sdk,
                modules_json = excluded.modules_json,
                is_android_project = excluded.is_android_project,
                last_opened_at = excluded.last_opened_at",
            params![
                project.id.to_string(),
                project.name,
                project.root_path.to_string_lossy().to_string(),
                project
                    .gradle_wrapper_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string()),
                serde_json::to_string(&project.language)?,
                project.application_id,
                project.compile_sdk.map(|v| v as i64),
                project.min_sdk.map(|v| v as i64),
                project.target_sdk.map(|v| v as i64),
                serde_json::to_string(&project.modules)?,
                i32::from(project.is_android_project),
                project.last_opened_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_recent_projects(&self, limit: usize) -> Result<Vec<Project>, PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, root_path, gradle_wrapper_path, language, application_id,
                    compile_sdk, min_sdk, target_sdk, modules_json, is_android_project, last_opened_at
             FROM projects
             ORDER BY last_opened_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<i64>>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, i32>(10)?,
                row.get::<_, String>(11)?,
            ))
        })?;

        let mut projects = Vec::new();
        for row in rows {
            let (
                id_str,
                name,
                root_path,
                wrapper,
                lang_json,
                app_id,
                compile_sdk,
                min_sdk,
                target_sdk,
                modules_json,
                is_android,
                last_opened_str,
            ) = row?;
            let id = Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4());
            let language: ProjectLanguage =
                serde_json::from_str(&lang_json).unwrap_or(ProjectLanguage::Unknown);
            let modules: Vec<String> = serde_json::from_str(&modules_json).unwrap_or_default();
            let last_opened_at = DateTime::parse_from_rfc3339(&last_opened_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            projects.push(Project {
                id,
                name,
                root_path: PathBuf::from(root_path),
                gradle_wrapper_path: wrapper.map(PathBuf::from),
                language,
                application_id: app_id,
                compile_sdk: compile_sdk.and_then(|v| u32::try_from(v).ok()),
                min_sdk: min_sdk.and_then(|v| u32::try_from(v).ok()),
                target_sdk: target_sdk.and_then(|v| u32::try_from(v).ok()),
                modules,
                last_opened_at,
                is_android_project: is_android != 0,
            });
        }
        Ok(projects)
    }

    pub fn remove_project(&self, id: Uuid) -> Result<(), PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute(
            "DELETE FROM projects WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    pub fn upsert_build_record(&self, record: &BuildRecord) -> Result<(), PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO build_history (
                id, project_id, project_name, target, status, started_at, duration_ms, artifact_path, error_summary
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                status = excluded.status,
                duration_ms = excluded.duration_ms,
                artifact_path = excluded.artifact_path,
                error_summary = excluded.error_summary",
            params![
                record.id.to_string(),
                record.project_id.to_string(),
                record.project_name,
                serde_json::to_string(&record.target)?,
                serde_json::to_string(&record.status)?,
                record.started_at.to_rfc3339(),
                record.duration_ms.map(|v| v as i64),
                record
                    .artifact_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string()),
                record.error_summary,
            ],
        )?;
        Ok(())
    }

    pub fn record_device(&self, device: &Device) -> Result<(), PersistenceError> {
        if device.is_mock {
            return Ok(());
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO device_history (serial, last_state, transport, model, manufacturer, product, device_codename, android_version, sdk_level, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(serial) DO UPDATE SET
                last_state = excluded.last_state,
                transport = excluded.transport,
                model = COALESCE(excluded.model, device_history.model),
                manufacturer = COALESCE(excluded.manufacturer, device_history.manufacturer),
                product = COALESCE(excluded.product, device_history.product),
                device_codename = COALESCE(excluded.device_codename, device_history.device_codename),
                android_version = COALESCE(excluded.android_version, device_history.android_version),
                sdk_level = COALESCE(excluded.sdk_level, device_history.sdk_level),
                last_seen_at = excluded.last_seen_at",
            params![
                device.serial,
                serde_json::to_string(&device.state)?,
                serde_json::to_string(&device.transport)?,
                device.model,
                device.manufacturer,
                device.product,
                device.device_codename,
                device.android_version,
                device.sdk_level.map(|v| v as i64),
                device.last_seen_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_device_history(&self, limit: usize) -> Result<Vec<Device>, PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT serial, last_state, transport, model, manufacturer, product, device_codename, android_version, sdk_level, last_seen_at
             FROM device_history
             ORDER BY last_seen_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, String>(9)?,
            ))
        })?;

        let mut devices = Vec::new();
        for row in rows {
            let (
                serial,
                state_json,
                transport_json,
                model,
                manufacturer,
                product,
                codename,
                android_ver,
                sdk_level,
                last_seen_str,
            ) = row?;
            let state: DeviceState =
                serde_json::from_str(&state_json).unwrap_or(DeviceState::Offline);
            let transport: DeviceTransport =
                serde_json::from_str(&transport_json).unwrap_or(DeviceTransport::Unknown);
            let last_seen_at = DateTime::parse_from_rfc3339(&last_seen_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            devices.push(Device {
                serial,
                state,
                transport,
                model,
                manufacturer,
                product,
                device_codename: codename,
                android_version: android_ver,
                sdk_level: sdk_level.and_then(|v| u32::try_from(v).ok()),
                transport_id: None,
                last_seen_at,
                is_mock: false,
            });
        }
        Ok(devices)
    }

    pub fn list_recent_builds(&self, limit: usize) -> Result<Vec<BuildRecord>, PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, project_name, target, status, started_at, duration_ms, artifact_path, error_summary
             FROM build_history
             ORDER BY started_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })?;

        let mut records = Vec::new();
        for row in rows {
            let (
                id_str,
                project_id_str,
                project_name,
                target_json,
                status_json,
                started_str,
                duration_ms,
                artifact,
                err_summary,
            ) = row?;
            records.push(BuildRecord {
                id: Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4()),
                project_id: Uuid::parse_str(&project_id_str).unwrap_or_else(|_| Uuid::new_v4()),
                project_name,
                target: serde_json::from_str(&target_json).unwrap_or(BuildTarget::DebugApk),
                status: serde_json::from_str(&status_json).unwrap_or(BuildStatus::Failed),
                started_at: DateTime::parse_from_rfc3339(&started_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                duration_ms: duration_ms.and_then(|v| u64::try_from(v).ok()),
                artifact_path: artifact.map(PathBuf::from),
                error_summary: err_summary,
            });
        }
        Ok(records)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES ('app_settings', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET
                value_json = excluded.value_json,
                updated_at = excluded.updated_at",
            params![json, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings, PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_ai_provider_metadata(
        &self,
        provider: &AiProviderConfig,
    ) -> Result<(), PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO ai_providers (id, name, kind, base_url, default_model, secret_ref, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                base_url = excluded.base_url,
                default_model = excluded.default_model,
                secret_ref = excluded.secret_ref,
                enabled = excluded.enabled",
            params![
                provider.id.to_string(),
                provider.name,
                serde_json::to_string(&provider.kind)?,
                provider.base_url,
                provider.default_model,
                provider.secret_ref,
                i32::from(provider.enabled),
            ],
        )?;
        Ok(())
    }

    pub fn list_ai_providers(&self) -> Result<Vec<AiProviderConfig>, PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, kind, base_url, default_model, secret_ref, enabled
             FROM ai_providers
             ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i32>(6)?,
            ))
        })?;
        let mut providers = Vec::new();
        for row in rows {
            let (id_str, name, kind_json, base_url, default_model, secret_ref, enabled) = row?;
            let id = Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4());
            let kind: AiProviderKind =
                serde_json::from_str(&kind_json).unwrap_or(AiProviderKind::OpenAiCompatible);
            providers.push(AiProviderConfig {
                id,
                name,
                kind,
                base_url,
                default_model,
                secret_ref,
                enabled: enabled != 0,
            });
        }
        Ok(providers)
    }

    pub fn get_ai_provider(&self, id: Uuid) -> Result<Option<AiProviderConfig>, PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT id, name, kind, base_url, default_model, secret_ref, enabled
                 FROM ai_providers
                 WHERE id = ?1",
                params![id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, i32>(6)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.map(
            |(id_str, name, kind_json, base_url, default_model, secret_ref, enabled)| {
                let id = Uuid::parse_str(&id_str).unwrap_or(id);
                let kind: AiProviderKind =
                    serde_json::from_str(&kind_json).unwrap_or(AiProviderKind::OpenAiCompatible);
                AiProviderConfig {
                    id,
                    name,
                    kind,
                    base_url,
                    default_model,
                    secret_ref,
                    enabled: enabled != 0,
                }
            },
        ))
    }

    pub fn delete_ai_provider(&self, id: Uuid) -> Result<(), PersistenceError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| PersistenceError::LockPoisoned)?;
        conn.execute(
            "DELETE FROM ai_providers WHERE id = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use droidforge_domain::ThemeMode;

    #[test]
    fn migrations_and_settings_roundtrip() {
        let db = Database::open_in_memory().expect("in-memory db should open");
        let settings = AppSettings {
            theme: ThemeMode::Light,
            auto_refresh_devices_secs: 30,
            ..Default::default()
        };
        db.save_settings(&settings).expect("save settings");
        let loaded = db.load_settings().expect("load settings");
        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.auto_refresh_devices_secs, 30);
    }

    #[test]
    fn projects_and_build_history_persist() {
        let db = Database::open_in_memory().expect("in-memory db should open");
        let project = Project {
            id: Uuid::new_v4(),
            name: "SampleApp".to_string(),
            root_path: PathBuf::from("/workspace/sample"),
            gradle_wrapper_path: Some(PathBuf::from("/workspace/sample/gradlew")),
            language: ProjectLanguage::Kotlin,
            application_id: Some("com.example.sample".to_string()),
            compile_sdk: Some(35),
            min_sdk: Some(24),
            target_sdk: Some(35),
            modules: vec![":app".to_string()],
            last_opened_at: Utc::now(),
            is_android_project: true,
        };
        db.upsert_project(&project).expect("upsert project");
        let list = db.list_recent_projects(10).expect("list projects");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].compile_sdk, Some(35));
        assert_eq!(list[0].modules, vec![":app".to_string()]);

        let build = BuildRecord {
            id: Uuid::new_v4(),
            project_id: list[0].id,
            project_name: list[0].name.clone(),
            target: BuildTarget::DebugApk,
            status: BuildStatus::Succeeded,
            started_at: Utc::now(),
            duration_ms: Some(4200),
            artifact_path: Some(PathBuf::from(
                "/workspace/sample/app/build/outputs/apk/debug/app-debug.apk",
            )),
            error_summary: None,
        };
        db.upsert_build_record(&build).expect("upsert build");
        let builds = db.list_recent_builds(10).expect("list builds");
        assert_eq!(builds.len(), 1);
        assert_eq!(builds[0].status, BuildStatus::Succeeded);

        db.remove_project(list[0].id).expect("remove project");
        assert!(db.list_recent_projects(10).expect("list empty").is_empty());
    }

    #[test]
    fn in_memory_secret_store_roundtrips_and_deletes() {
        let store = InMemorySecretStore::new();
        assert_eq!(store.get_secret("api_key").expect("get empty"), None);
        store.set_secret("api_key", "super-secret").expect("set");
        assert_eq!(
            store.get_secret("api_key").expect("get set").as_deref(),
            Some("super-secret")
        );
        store.delete_secret("api_key").expect("delete");
        assert_eq!(store.get_secret("api_key").expect("get deleted"), None);
    }

    #[test]
    fn migrations_are_idempotent() {
        let db = Database::open_in_memory().expect("open");
        db.run_migrations()
            .expect("second migration run should succeed");
    }

    #[test]
    fn ai_provider_metadata_roundtrips_without_secrets() {
        let db = Database::open_in_memory().expect("open");
        let cfg = AiProviderConfig {
            id: Uuid::new_v4(),
            name: "My OpenAI".to_string(),
            kind: AiProviderKind::OpenAi,
            base_url: Some("https://api.openai.com".to_string()),
            default_model: "gpt-4o-mini".to_string(),
            secret_ref: "droidforge_ai_test_ref".to_string(),
            enabled: true,
        };
        db.save_ai_provider_metadata(&cfg).expect("save provider");
        let list = db.list_ai_providers().expect("list providers");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "My OpenAI");
        assert_eq!(list[0].secret_ref, "droidforge_ai_test_ref");

        let found = db.get_ai_provider(cfg.id).expect("get provider");
        assert_eq!(found.as_ref().map(|c| c.id), Some(cfg.id));

        db.delete_ai_provider(cfg.id).expect("delete provider");
        assert!(db.list_ai_providers().expect("list empty").is_empty());
    }

    #[test]
    fn legacy_settings_json_deserializes_with_defaults() {
        let db = Database::open_in_memory().expect("open");
        let legacy = r#"{"theme":"Dark","use_mock_adb_when_unavailable":false,"sdk_root_override":null,"adb_path_override":null,"scrcpy_path_override":null,"auto_refresh_devices_secs":15,"logcat_buffer_capacity":10000}"#;
        let parsed: AppSettings = serde_json::from_str(legacy).expect("legacy json parses");
        assert_eq!(parsed.ai_request_timeout_secs, 45);
        assert_eq!(parsed.editor_tab_size, 4);
        assert!(parsed.editor_show_line_numbers);
        db.save_settings(&parsed).expect("save legacy upgraded");
    }
}
