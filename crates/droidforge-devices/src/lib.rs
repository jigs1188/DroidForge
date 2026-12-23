//! Device discovery and enrichment service backed by `AdbClient`.

use std::sync::Arc;

use chrono::Utc;
use droidforge_adb::{AdbClient, AdbError};
use droidforge_domain::{AdbStatus, Device, DeviceState};
use droidforge_persistence::Database;
use thiserror::Error;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

#[derive(Debug, Error)]
pub enum DeviceManagerError {
    #[error("ADB error: {0}")]
    Adb(#[from] AdbError),
    #[error("persistence error: {0}")]
    Persistence(#[from] droidforge_persistence::PersistenceError),
}

/// Snapshot returned by a device refresh operation.
#[derive(Debug, Clone)]
pub struct DeviceRefreshResult {
    pub adb: AdbStatus,
    pub devices: Vec<Device>,
}

/// Manages Android device discovery, single-roundtrip metadata enrichment, and history persistence.
#[derive(Debug, Clone)]
pub struct DeviceManager {
    adb: Arc<dyn AdbClient>,
    db: Option<Database>,
}

impl DeviceManager {
    pub fn new(adb: Arc<dyn AdbClient>, db: Option<Database>) -> Self {
        Self { adb, db }
    }

    pub fn adb_client(&self) -> Arc<dyn AdbClient> {
        Arc::clone(&self.adb)
    }

    /// Probe ADB availability and enumerate/enrich all attached devices.
    pub async fn refresh(&self, cancel: CancellationToken) -> DeviceRefreshResult {
        let adb_status = self.adb.probe(cancel.clone()).await;
        if !adb_status.available {
            return DeviceRefreshResult {
                adb: adb_status,
                devices: Vec::new(),
            };
        }

        let raw_devices = match self.adb.list_devices(cancel.clone()).await {
            Ok(list) => list,
            Err(err) => {
                warn!(error = %err, "failed to list ADB devices");
                let mut status = adb_status;
                status.error = Some(err.to_string());
                return DeviceRefreshResult {
                    adb: status,
                    devices: Vec::new(),
                };
            }
        };

        let mut devices = Vec::with_capacity(raw_devices.len());
        let now = Utc::now();

        for raw in raw_devices {
            let mut device = Device {
                serial: raw.serial.clone(),
                state: raw.state.clone(),
                transport: raw.transport,
                model: raw.model,
                manufacturer: None,
                product: raw.product,
                device_codename: raw.device_codename,
                android_version: None,
                sdk_level: None,
                transport_id: raw.transport_id,
                last_seen_at: now,
                is_mock: self.adb.is_mock(),
            };

            if device.state == DeviceState::Online {
                self.enrich_device(&mut device, cancel.clone()).await;
            }

            if let Some(db) = &self.db
                && let Err(err) = db.record_device(&device)
            {
                warn!(serial = %device.serial, error = %err, "failed to persist device history");
            }

            devices.push(device);
        }

        debug!(
            count = devices.len(),
            is_mock = adb_status.is_mock,
            "refreshed devices"
        );
        DeviceRefreshResult {
            adb: adb_status,
            devices,
        }
    }

    async fn enrich_device(&self, device: &mut Device, cancel: CancellationToken) {
        if let Ok(props) = self.adb.get_all_props(&device.serial, cancel).await {
            if let Some(mfg) = props
                .get("ro.product.manufacturer")
                .filter(|s| !s.is_empty())
            {
                device.manufacturer = Some(mfg.clone());
            }
            if device.model.is_none()
                && let Some(model) = props.get("ro.product.model").filter(|s| !s.is_empty())
            {
                device.model = Some(model.clone());
            }
            if let Some(ver) = props
                .get("ro.build.version.release")
                .filter(|s| !s.is_empty())
            {
                device.android_version = Some(ver.clone());
            }
            if let Some(sdk_raw) = props.get("ro.build.version.sdk") {
                device.sdk_level = sdk_raw.trim().parse::<u32>().ok();
            }
        }
    }

    pub fn load_history(&self, limit: usize) -> Vec<Device> {
        let Some(db) = &self.db else {
            return Vec::new();
        };
        db.list_device_history(limit).unwrap_or_default()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use droidforge_adb::MockAdbClient;

    #[tokio::test]
    async fn enriches_online_mock_devices_and_skips_history_write() {
        let db = Database::open_in_memory().expect("in-memory db");
        let adb = Arc::new(MockAdbClient::with_sample_devices());
        let manager = DeviceManager::new(adb, Some(db.clone()));

        let res = manager.refresh(CancellationToken::new()).await;
        assert!(res.adb.available);
        assert!(res.adb.is_mock);
        assert_eq!(res.devices.len(), 2);

        let online = res
            .devices
            .iter()
            .find(|d| d.state == DeviceState::Online)
            .expect("online mock device");
        assert_eq!(online.manufacturer.as_deref(), Some("Google"));
        assert_eq!(online.android_version.as_deref(), Some("15"));
        assert_eq!(online.sdk_level, Some(35));
        assert!(online.is_mock);

        // Mock devices must never be written into real device history.
        assert!(db.list_device_history(10).expect("history").is_empty());
    }
}
