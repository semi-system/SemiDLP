//! Thin wrapper over the Windows Filtering Platform management API.

use std::ffi::c_void;
use std::mem::zeroed;
use std::ptr;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::core::GUID;

const PROVIDER: GUID = GUID::from_u128(0x5e31d1b0_53d1_4c0e_9a5e_0d1b00000001);
const SUBLAYER: GUID = GUID::from_u128(0x5e31d1b0_53d1_4c0e_9a5e_0d1b00000002);
/// Filter keys count up from here, so `remove` can find every one of them.
const FILTER_BASE: u128 = 0x5e31d1b0_53d1_4c0e_9a5e_0d1b00010000;
const MAX_FILTERS: u128 = 512;

const RPC_C_AUTHN_WINNT: u32 = 10;
const FWP_E_FILTER_NOT_FOUND: u32 = 0x8032_0003;
const FWP_E_PROVIDER_NOT_FOUND: u32 = 0x8032_0005;
const FWP_E_SUBLAYER_NOT_FOUND: u32 = 0x8032_0007;

const TCP: u8 = 6;
const UDP: u8 = 17;

const PERMIT_WEIGHT: u8 = 15;
const BLOCK_WEIGHT: u8 = 0;

const LAYERS: [GUID; 2] = [
    FWPM_LAYER_ALE_AUTH_CONNECT_V4,
    FWPM_LAYER_ALE_AUTH_CONNECT_V6,
];

#[derive(Clone, Copy, PartialEq)]
pub enum Lifetime {
    /// Removed when the process exits.
    Session,
    /// Survives a restart, with a boot-time block until the service starts.
    Persistent,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(code: u32, what: &str) -> Result<(), String> {
    match code {
        0 => Ok(()),
        5 => Err(format!("{what}: access denied, run as administrator")),
        _ => Err(format!("{what}: 0x{code:08x}")),
    }
}

/// Refuses to continue unless the firmware says this is a virtual machine.
pub fn require_vm() -> Result<(), String> {
    let key = wide(r"HARDWARE\DESCRIPTION\System\BIOS");
    let is_vm = ["SystemManufacturer", "SystemProductName"]
        .iter()
        .any(|name| {
            let name = wide(name);
            let mut buffer = [0u16; 256];
            let mut size = size_of_val(&buffer) as u32;
            // SAFETY: strings are NUL-terminated and `size` matches the buffer.
            let code = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    key.as_ptr(),
                    name.as_ptr(),
                    RRF_RT_REG_SZ,
                    ptr::null_mut(),
                    buffer.as_mut_ptr().cast(),
                    &mut size,
                )
            };
            let text = String::from_utf16_lossy(&buffer);
            code == 0
                && ["VMware", "Virtual Machine", "VirtualBox", "QEMU"]
                    .iter()
                    .any(|vm| text.contains(vm))
        });
    if is_vm {
        Ok(())
    } else {
        Err("not a virtual machine, refusing to change network filters".into())
    }
}

/// An application identifier allocated by WFP.
struct AppId(*mut FWP_BYTE_BLOB);

impl AppId {
    fn of(path: &str) -> Result<Self, String> {
        let name = wide(path);
        let mut blob = ptr::null_mut();
        // SAFETY: `name` is NUL-terminated and `blob` is a valid out pointer.
        let code = unsafe { FwpmGetAppIdFromFileName0(name.as_ptr(), &mut blob) };
        check(code, path).map(|()| Self(blob))
    }
}

impl Drop for AppId {
    fn drop(&mut self) {
        let mut memory: *mut c_void = self.0.cast();
        // SAFETY: the blob came from WFP and is freed once.
        unsafe { FwpmFreeMemory0(&mut memory) };
    }
}

enum Condition<'a> {
    App(&'a AppId),
    Loopback,
    Protocol(u8),
    RemotePort(u16),
}

impl Condition<'_> {
    fn raw(&self) -> FWPM_FILTER_CONDITION0 {
        let (field, matching, kind, value) = match self {
            Self::App(id) => (
                FWPM_CONDITION_ALE_APP_ID,
                FWP_MATCH_EQUAL,
                FWP_BYTE_BLOB_TYPE,
                FWP_CONDITION_VALUE0_0 { byteBlob: id.0 },
            ),
            Self::Loopback => (
                FWPM_CONDITION_FLAGS,
                FWP_MATCH_FLAGS_ALL_SET,
                FWP_UINT32,
                FWP_CONDITION_VALUE0_0 {
                    uint32: FWP_CONDITION_FLAG_IS_LOOPBACK,
                },
            ),
            Self::Protocol(number) => (
                FWPM_CONDITION_IP_PROTOCOL,
                FWP_MATCH_EQUAL,
                FWP_UINT8,
                FWP_CONDITION_VALUE0_0 { uint8: *number },
            ),
            Self::RemotePort(port) => (
                FWPM_CONDITION_IP_REMOTE_PORT,
                FWP_MATCH_EQUAL,
                FWP_UINT16,
                FWP_CONDITION_VALUE0_0 { uint16: *port },
            ),
        };
        FWPM_FILTER_CONDITION0 {
            fieldKey: field,
            matchType: matching,
            conditionValue: FWP_CONDITION_VALUE0 {
                r#type: kind,
                Anonymous: value,
            },
        }
    }
}

pub struct Engine(HANDLE);

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: the handle is valid and closed once. A dynamic session
        // removes its filters here.
        unsafe { FwpmEngineClose0(self.0) };
    }
}

impl Engine {
    pub fn open(dynamic: bool) -> Result<Self, String> {
        // SAFETY: an all-zero session is documented as valid.
        let mut session: FWPM_SESSION0 = unsafe { zeroed() };
        if dynamic {
            session.flags = FWPM_SESSION_FLAG_DYNAMIC;
        }
        let mut handle = ptr::null_mut();
        // SAFETY: all pointers are valid for the duration of the call.
        let code = unsafe {
            FwpmEngineOpen0(
                ptr::null(),
                RPC_C_AUTHN_WINNT,
                ptr::null(),
                &session,
                &mut handle,
            )
        };
        check(code, "open filter engine").map(|()| Self(handle))
    }

    /// Runs `body` so that either every change is applied or none is.
    fn transaction<T>(&self, body: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        // SAFETY: the engine handle is valid in all three calls below.
        check(
            unsafe { FwpmTransactionBegin0(self.0, 0) },
            "begin transaction",
        )?;
        match body() {
            Ok(value) => {
                check(unsafe { FwpmTransactionCommit0(self.0) }, "commit")?;
                Ok(value)
            }
            Err(e) => {
                unsafe { FwpmTransactionAbort0(self.0) };
                Err(e)
            }
        }
    }

    /// Blocks all outbound traffic except loopback, `apps`, and Windows DNS and
    /// DHCP. Returns the number of filters added.
    pub fn apply(&self, apps: &[String], lifetime: Lifetime) -> Result<u128, String> {
        let app_ids = apps
            .iter()
            .map(|path| AppId::of(path))
            .collect::<Result<Vec<_>, _>>()?;
        let root = std::env::var("SystemRoot").map_err(|e| e.to_string())?;
        let svchost = AppId::of(&format!(r"{root}\System32\svchost.exe"))?;

        self.transaction(|| {
            self.add_provider(lifetime)?;
            self.add_sublayer(lifetime)?;
            let mut next = 0;
            let normal = match lifetime {
                Lifetime::Session => 0,
                Lifetime::Persistent => FWPM_FILTER_FLAG_PERSISTENT,
            };
            for layer in LAYERS {
                let mut permit = |conditions: &[Condition]| {
                    self.add_filter(&mut next, layer, conditions, true, normal)
                };
                permit(&[Condition::Loopback])?;
                for id in &app_ids {
                    permit(&[Condition::App(id)])?;
                }
                // DNS over UDP and TCP, then DHCP for IPv4 and IPv6.
                for (protocol, port) in [(UDP, 53), (TCP, 53), (UDP, 67), (UDP, 547)] {
                    permit(&[
                        Condition::App(&svchost),
                        Condition::Protocol(protocol),
                        Condition::RemotePort(port),
                    ])?;
                }
                self.add_filter(&mut next, layer, &[], false, normal)?;
                if lifetime == Lifetime::Persistent {
                    // Covers the gap before the filtering service starts.
                    let boot = FWPM_FILTER_FLAG_BOOTTIME;
                    self.add_filter(&mut next, layer, &[Condition::Loopback], true, boot)?;
                    self.add_filter(&mut next, layer, &[], false, boot)?;
                }
            }
            Ok(next)
        })
    }

    fn add_provider(&self, lifetime: Lifetime) -> Result<(), String> {
        let mut name = wide("SemiDLP spike S3");
        // SAFETY: all-zero is a valid starting value for this C struct.
        let mut provider: FWPM_PROVIDER0 = unsafe { zeroed() };
        provider.providerKey = PROVIDER;
        provider.displayData.name = name.as_mut_ptr();
        if lifetime == Lifetime::Persistent {
            provider.flags = FWPM_PROVIDER_FLAG_PERSISTENT;
        }
        // SAFETY: `provider` and the name it points to outlive the call.
        let code = unsafe { FwpmProviderAdd0(self.0, &provider, ptr::null_mut()) };
        check(code, "add provider")
    }

    fn add_sublayer(&self, lifetime: Lifetime) -> Result<(), String> {
        let mut name = wide("SemiDLP spike S3");
        let mut provider = PROVIDER;
        // SAFETY: all-zero is a valid starting value for this C struct.
        let mut sublayer: FWPM_SUBLAYER0 = unsafe { zeroed() };
        sublayer.subLayerKey = SUBLAYER;
        sublayer.displayData.name = name.as_mut_ptr();
        sublayer.providerKey = &mut provider;
        sublayer.weight = u16::MAX;
        if lifetime == Lifetime::Persistent {
            sublayer.flags = FWPM_SUBLAYER_FLAG_PERSISTENT;
        }
        // SAFETY: `sublayer` and everything it points to outlive the call.
        let code = unsafe { FwpmSubLayerAdd0(self.0, &sublayer, ptr::null_mut()) };
        check(code, "add sublayer")
    }

    fn add_filter(
        &self,
        next: &mut u128,
        layer: GUID,
        conditions: &[Condition],
        permit: bool,
        flags: u32,
    ) -> Result<(), String> {
        if *next >= MAX_FILTERS {
            return Err("too many filters".into());
        }
        let mut name = wide(if permit {
            "SemiDLP S3 permit"
        } else {
            "SemiDLP S3 block"
        });
        let mut provider = PROVIDER;
        let mut raw: Vec<_> = conditions.iter().map(Condition::raw).collect();
        // SAFETY: all-zero is a valid starting value for this C struct.
        let mut filter: FWPM_FILTER0 = unsafe { zeroed() };
        filter.filterKey = GUID::from_u128(FILTER_BASE + *next);
        filter.displayData.name = name.as_mut_ptr();
        filter.flags = flags;
        filter.providerKey = &mut provider;
        filter.layerKey = layer;
        filter.subLayerKey = SUBLAYER;
        filter.weight = FWP_VALUE0 {
            r#type: FWP_UINT8,
            Anonymous: FWP_VALUE0_0 {
                uint8: if permit { PERMIT_WEIGHT } else { BLOCK_WEIGHT },
            },
        };
        filter.numFilterConditions = raw.len() as u32;
        filter.filterCondition = raw.as_mut_ptr();
        filter.action.r#type = if permit {
            FWP_ACTION_PERMIT
        } else {
            FWP_ACTION_BLOCK
        };
        // SAFETY: `filter` and everything it points to outlive the call.
        let code = unsafe { FwpmFilterAdd0(self.0, &filter, ptr::null_mut(), ptr::null_mut()) };
        check(code, &format!("add filter {next}"))?;
        *next += 1;
        Ok(())
    }

    /// Removes everything this spike may have installed.
    pub fn remove(&self) -> Result<u128, String> {
        self.transaction(|| {
            let mut removed = 0;
            for i in 0..MAX_FILTERS {
                let key = GUID::from_u128(FILTER_BASE + i);
                // SAFETY: the engine handle and key are valid.
                match unsafe { FwpmFilterDeleteByKey0(self.0, &key) } {
                    0 => removed += 1,
                    FWP_E_FILTER_NOT_FOUND => {}
                    code => check(code, "delete filter")?,
                }
            }
            // SAFETY: the engine handle and key are valid.
            match unsafe { FwpmSubLayerDeleteByKey0(self.0, &SUBLAYER) } {
                FWP_E_SUBLAYER_NOT_FOUND => {}
                code => check(code, "delete sublayer")?,
            }
            // SAFETY: the engine handle and key are valid.
            match unsafe { FwpmProviderDeleteByKey0(self.0, &PROVIDER) } {
                FWP_E_PROVIDER_NOT_FOUND => {}
                code => check(code, "delete provider")?,
            }
            Ok(removed)
        })
    }
}
