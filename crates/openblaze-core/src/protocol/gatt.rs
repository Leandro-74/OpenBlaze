//! Confirmed GATT UUID registry for the Zeblaze GTR 3 Pro.
//!
//! The values come from a physical `inspect` run. Service UUIDs use the
//! Realtek base for vendor services. Several characteristics inside those
//! services use the Bluetooth SIG base instead, so each UUID is registered
//! explicitly.

use uuid::Uuid;

const VENDOR_BASE: u128 = 0x3c17_d293_8e48_14fe_2e4d_a212;
const SIG_BASE: u128 = 0x0000_1000_8000_0080_5f9b_34fb;

const fn vendor_uuid(short: u16) -> Uuid {
    Uuid::from_u128(((short as u128) << 96) | VENDOR_BASE)
}

const fn sig_uuid(short: u16) -> Uuid {
    Uuid::from_u128(((short as u128) << 96) | SIG_BASE)
}

/// FitCloudPro command service.
pub const FITCLOUD_SERVICE: Uuid = vendor_uuid(0x01ff);
/// FitCloudPro command write channel.
pub const FITCLOUD_WRITE: Uuid = sig_uuid(0xff02);
/// FitCloudPro response and notification channel.
pub const FITCLOUD_NOTIFY: Uuid = sig_uuid(0xff03);
/// FitCloudPro metadata channel.
pub const FITCLOUD_META: Uuid = sig_uuid(0xff04);

/// Realtek vendor information and OTA entry service.
pub const REALTEK_INFO_SERVICE: Uuid = vendor_uuid(0xd0ff);
/// Realtek OTA entry characteristic. Writing to it can start a firmware update.
pub const REALTEK_OTA_ENTRY: Uuid = sig_uuid(0xffd1);
/// Realtek device address characteristic. The value is sensitive.
pub const REALTEK_INFO_FFD2: Uuid = sig_uuid(0xffd2);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFD3: Uuid = sig_uuid(0xffd3);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFD4: Uuid = sig_uuid(0xffd4);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFE0: Uuid = sig_uuid(0xffe0);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFE1: Uuid = sig_uuid(0xffe1);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFF1: Uuid = sig_uuid(0xfff1);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFF3: Uuid = sig_uuid(0xfff3);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFF4: Uuid = sig_uuid(0xfff4);
/// Realtek vendor metadata characteristic.
pub const REALTEK_INFO_FFF5: Uuid = sig_uuid(0xfff5);

/// Realtek DFU and bulk transfer service.
pub const REALTEK_DFU_SERVICE: Uuid = vendor_uuid(0x6287);
/// Realtek DFU data channel. Writing to it can corrupt firmware.
pub const REALTEK_DFU_WRITE: Uuid = vendor_uuid(0x6387);
/// Realtek DFU control and status channel. Writing to it can corrupt firmware.
pub const REALTEK_DFU_NOTIFY: Uuid = vendor_uuid(0x6487);

/// WeChat Sport simple BLE protocol service.
pub const WECHAT_SPORT_SERVICE: Uuid = sig_uuid(0xfee7);
/// WeChat pedometer measurement characteristic.
pub const WECHAT_PEDOMETER: Uuid = sig_uuid(0xfea1);
/// WeChat device address characteristic. The value is sensitive.
pub const WECHAT_DEVICE_ADDRESS: Uuid = sig_uuid(0xfec9);

/// Generic Access service.
pub const GENERIC_ACCESS_SERVICE: Uuid = sig_uuid(0x1800);
/// Device Name characteristic.
pub const DEVICE_NAME_CHARACTERISTIC: Uuid = sig_uuid(0x2a00);
/// Appearance characteristic.
pub const APPEARANCE_CHARACTERISTIC: Uuid = sig_uuid(0x2a01);
/// Peripheral Preferred Connection Parameters characteristic.
pub const PREFERRED_CONNECTION_PARAMETERS: Uuid = sig_uuid(0x2a04);
/// Central Address Resolution characteristic.
pub const CENTRAL_ADDRESS_RESOLUTION: Uuid = sig_uuid(0x2aa6);

/// Generic Attribute service.
pub const GENERIC_ATTRIBUTE_SERVICE: Uuid = sig_uuid(0x1801);
/// Service Changed characteristic.
pub const SERVICE_CHANGED: Uuid = sig_uuid(0x2a05);
/// Database Hash characteristic.
pub const DATABASE_HASH: Uuid = sig_uuid(0x2b3a);

/// Client Characteristic Configuration descriptor.
pub const CLIENT_CHARACTERISTIC_CONFIGURATION: Uuid = sig_uuid(0x2902);

/// Returns a human-readable name for a confirmed service.
#[must_use]
pub fn describe_service(uuid: Uuid) -> Option<&'static str> {
    if uuid == FITCLOUD_SERVICE {
        Some("FitCloudPro command service")
    } else if uuid == REALTEK_INFO_SERVICE {
        Some("Realtek vendor information and OTA entry")
    } else if uuid == REALTEK_DFU_SERVICE {
        Some("Realtek DFU and bulk transfer")
    } else if uuid == WECHAT_SPORT_SERVICE {
        Some("WeChat Sport")
    } else if uuid == GENERIC_ACCESS_SERVICE {
        Some("Generic Access")
    } else if uuid == GENERIC_ATTRIBUTE_SERVICE {
        Some("Generic Attribute")
    } else {
        None
    }
}

/// Returns a human-readable name for a confirmed characteristic.
#[must_use]
pub fn describe_characteristic(uuid: Uuid) -> Option<&'static str> {
    if uuid == FITCLOUD_WRITE {
        Some("FitCloudPro write")
    } else if uuid == FITCLOUD_NOTIFY {
        Some("FitCloudPro notify")
    } else if uuid == FITCLOUD_META {
        Some("FitCloudPro metadata")
    } else if uuid == REALTEK_OTA_ENTRY {
        Some("Realtek OTA entry (do not write)")
    } else if uuid == REALTEK_INFO_FFD2 {
        Some("Realtek device address (sensitive)")
    } else if uuid == REALTEK_INFO_FFD3 {
        Some("Realtek vendor metadata FFD3")
    } else if uuid == REALTEK_INFO_FFD4 {
        Some("Realtek vendor metadata FFD4")
    } else if uuid == REALTEK_INFO_FFE0 {
        Some("Realtek vendor metadata FFE0")
    } else if uuid == REALTEK_INFO_FFE1 {
        Some("Realtek vendor metadata FFE1")
    } else if uuid == REALTEK_INFO_FFF1 {
        Some("Realtek vendor metadata FFF1")
    } else if uuid == REALTEK_INFO_FFF3 {
        Some("Realtek vendor metadata FFF3")
    } else if uuid == REALTEK_INFO_FFF4 {
        Some("Realtek vendor metadata FFF4")
    } else if uuid == REALTEK_INFO_FFF5 {
        Some("Realtek vendor metadata FFF5")
    } else if uuid == REALTEK_DFU_WRITE {
        Some("Realtek DFU data (do not write)")
    } else if uuid == REALTEK_DFU_NOTIFY {
        Some("Realtek DFU control (do not write)")
    } else if uuid == WECHAT_PEDOMETER {
        Some("WeChat pedometer")
    } else if uuid == WECHAT_DEVICE_ADDRESS {
        Some("WeChat device address (sensitive)")
    } else if uuid == DEVICE_NAME_CHARACTERISTIC {
        Some("Device Name")
    } else if uuid == APPEARANCE_CHARACTERISTIC {
        Some("Appearance")
    } else if uuid == PREFERRED_CONNECTION_PARAMETERS {
        Some("Peripheral Preferred Connection Parameters")
    } else if uuid == CENTRAL_ADDRESS_RESOLUTION {
        Some("Central Address Resolution")
    } else if uuid == SERVICE_CHANGED {
        Some("Service Changed")
    } else if uuid == DATABASE_HASH {
        Some("Database Hash")
    } else {
        None
    }
}

/// Returns true for characteristics that must not be written by accident.
///
/// These characteristics drive firmware updates or raw DFU transfers.
#[must_use]
pub fn is_unsafe_write_characteristic(uuid: Uuid) -> bool {
    uuid == REALTEK_OTA_ENTRY || uuid == REALTEK_DFU_WRITE || uuid == REALTEK_DFU_NOTIFY
}

/// Returns true for characteristics whose values reveal a device address.
#[must_use]
pub fn is_sensitive_characteristic(uuid: Uuid) -> bool {
    uuid == REALTEK_INFO_FFD2 || uuid == WECHAT_DEVICE_ADDRESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_and_sig_bases_are_correct() {
        assert_eq!(
            FITCLOUD_SERVICE.to_string(),
            "000001ff-3c17-d293-8e48-14fe2e4da212"
        );
        assert_eq!(
            FITCLOUD_WRITE.to_string(),
            "0000ff02-0000-1000-8000-00805f9b34fb"
        );
        assert_eq!(
            REALTEK_DFU_WRITE.to_string(),
            "00006387-3c17-d293-8e48-14fe2e4da212"
        );
        assert_eq!(
            WECHAT_PEDOMETER.to_string(),
            "0000fea1-0000-1000-8000-00805f9b34fb"
        );
    }

    #[test]
    fn all_confirmed_services_have_names() {
        for uuid in [
            FITCLOUD_SERVICE,
            REALTEK_INFO_SERVICE,
            REALTEK_DFU_SERVICE,
            WECHAT_SPORT_SERVICE,
            GENERIC_ACCESS_SERVICE,
            GENERIC_ATTRIBUTE_SERVICE,
        ] {
            assert!(describe_service(uuid).is_some(), "missing name for {uuid}");
        }
        assert!(describe_service(Uuid::from_u128(0x180A)).is_none());
        assert!(describe_service(Uuid::from_u128(0x180F)).is_none());
    }

    #[test]
    fn all_confirmed_characteristics_have_names() {
        for uuid in [
            FITCLOUD_WRITE,
            FITCLOUD_NOTIFY,
            FITCLOUD_META,
            REALTEK_OTA_ENTRY,
            REALTEK_INFO_FFD2,
            REALTEK_INFO_FFD3,
            REALTEK_INFO_FFD4,
            REALTEK_INFO_FFE0,
            REALTEK_INFO_FFE1,
            REALTEK_INFO_FFF1,
            REALTEK_INFO_FFF3,
            REALTEK_INFO_FFF4,
            REALTEK_INFO_FFF5,
            REALTEK_DFU_WRITE,
            REALTEK_DFU_NOTIFY,
            WECHAT_PEDOMETER,
            WECHAT_DEVICE_ADDRESS,
            DEVICE_NAME_CHARACTERISTIC,
            APPEARANCE_CHARACTERISTIC,
            PREFERRED_CONNECTION_PARAMETERS,
            CENTRAL_ADDRESS_RESOLUTION,
            SERVICE_CHANGED,
            DATABASE_HASH,
        ] {
            assert!(
                describe_characteristic(uuid).is_some(),
                "missing name for {uuid}"
            );
        }
        assert!(describe_characteristic(Uuid::from_u128(0x2A29)).is_none());
    }

    #[test]
    fn ota_and_dfu_writes_are_unsafe() {
        assert!(is_unsafe_write_characteristic(REALTEK_OTA_ENTRY));
        assert!(is_unsafe_write_characteristic(REALTEK_DFU_WRITE));
        assert!(is_unsafe_write_characteristic(REALTEK_DFU_NOTIFY));
        assert!(!is_unsafe_write_characteristic(FITCLOUD_WRITE));
        assert!(!is_unsafe_write_characteristic(FITCLOUD_NOTIFY));
        assert!(!is_unsafe_write_characteristic(WECHAT_PEDOMETER));
    }

    #[test]
    fn device_address_characteristics_are_sensitive() {
        assert!(is_sensitive_characteristic(REALTEK_INFO_FFD2));
        assert!(is_sensitive_characteristic(WECHAT_DEVICE_ADDRESS));
        assert!(!is_sensitive_characteristic(FITCLOUD_WRITE));
        assert!(!is_sensitive_characteristic(WECHAT_PEDOMETER));
        assert!(!is_sensitive_characteristic(REALTEK_INFO_FFD3));
    }
}
