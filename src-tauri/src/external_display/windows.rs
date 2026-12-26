//! Windows Configuration Manager: present COM interfaces and hot-plug notifications.
//! No CreateFile, serial reads, writes, signal changes, or probing.
use super::discovery::Interface;
use ::windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::*,
            Properties::{DEVPKEY_Device_InstanceId, DEVPROP_TYPE_STRING, DEVPROPTYPE},
            SerialCommunication::DEVPKEY_DeviceInterface_Serial_PortName,
        },
        Foundation::DEVPROPKEY,
        System::Ioctl::GUID_DEVINTERFACE_COMPORT,
    },
    core::PCWSTR,
};
use std::{ffi::c_void, mem::size_of, sync::mpsc::SyncSender};

const MAX_LIST_UNITS: u32 = 1_048_576;
const MAX_PROPERTY_BYTES: u32 = 65_536;
const MAX_ATTEMPTS: usize = 3;

fn property(path: &[u16], key: &DEVPROPKEY) -> Option<String> {
    let mut kind = DEVPROPTYPE::default();
    let mut bytes = 0;
    // SAFETY: path is nul-terminated; the size query has no output buffer.
    let result = unsafe {
        CM_Get_Device_Interface_PropertyW(
            PCWSTR(path.as_ptr()),
            key,
            &mut kind,
            None,
            &mut bytes,
            0,
        )
    };
    if result != CR_BUFFER_SMALL
        || !(2..=MAX_PROPERTY_BYTES).contains(&bytes)
        || !bytes.is_multiple_of(2)
    {
        return None;
    }
    let mut buffer = vec![0u16; (bytes / 2) as usize];
    // SAFETY: the allocated UTF-16 buffer has exactly the advertised byte capacity.
    let result = unsafe {
        CM_Get_Device_Interface_PropertyW(
            PCWSTR(path.as_ptr()),
            key,
            &mut kind,
            Some(buffer.as_mut_ptr().cast()),
            &mut bytes,
            0,
        )
    };
    if result != CR_SUCCESS
        || kind != DEVPROP_TYPE_STRING
        || bytes < 2
        || !bytes.is_multiple_of(2)
        || bytes as usize > buffer.len() * 2
    {
        return None;
    }
    let value = &buffer[..(bytes / 2) as usize];
    let end = value.iter().position(|&unit| unit == 0)?;
    if end == 0 {
        return None;
    }
    String::from_utf16(&value[..end]).ok()
}

pub(super) fn enumerate() -> Result<Vec<Interface>, String> {
    // Bounded retry if a hot-plug changes list length between size and retrieval.
    for _ in 0..MAX_ATTEMPTS {
        let mut units = 0;
        // SAFETY: present interface class GUID and valid size pointer; no device is opened.
        let result = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut units,
                &GUID_DEVINTERFACE_COMPORT,
                PCWSTR::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result != CR_SUCCESS || units == 0 || units > MAX_LIST_UNITS {
            return Err("Unable to size COM interface list".into());
        }
        let mut buffer = vec![0u16; units as usize];
        // SAFETY: mutable buffer is sized in UTF-16 code units as required.
        let result = unsafe {
            CM_Get_Device_Interface_ListW(
                &GUID_DEVINTERFACE_COMPORT,
                PCWSTR::null(),
                &mut buffer,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result == CR_BUFFER_SMALL {
            continue;
        }
        if result != CR_SUCCESS {
            return Err("Unable to enumerate COM interfaces".into());
        }
        let mut interfaces = Vec::new();
        for value in buffer
            .split(|&unit| unit == 0)
            .take_while(|part| !part.is_empty())
        {
            let Ok(path) = String::from_utf16(value) else {
                continue;
            };
            let mut terminated = value.to_vec();
            terminated.push(0);
            interfaces.push(Interface {
                path,
                instance_id: property(&terminated, &DEVPKEY_Device_InstanceId),
                port_name: property(&terminated, &DEVPKEY_DeviceInterface_Serial_PortName),
            });
        }
        return Ok(interfaces);
    }
    Err("COM interface inventory changed during bounded scan".into())
}

pub(super) struct Registration {
    handle: HCMNOTIFICATION,
    // Keep callback context alive until CM_Unregister_Notification has drained callbacks.
    context: Option<Box<SyncSender<()>>>,
}

unsafe extern "system" fn changed(
    _handle: HCMNOTIFICATION,
    context: *const c_void,
    action: CM_NOTIFY_ACTION,
    _data: *const CM_NOTIFY_EVENT_DATA,
    _size: u32,
) -> u32 {
    if !context.is_null()
        && matches!(
            action,
            CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL | CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL
        )
    {
        // SAFETY: Registration owns this stable Box until successful unregistration.
        let sender = unsafe { &*context.cast::<SyncSender<()>>() };
        // Never block in a callback; capacity one coalesces bursts.
        let _ = sender.try_send(());
    }
    0
}

impl Registration {
    pub(super) fn new(sender: SyncSender<()>) -> Result<Self, String> {
        let context = Box::new(sender);
        let filter = CM_NOTIFY_FILTER {
            cbSize: size_of::<CM_NOTIFY_FILTER>() as u32,
            FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
            u: CM_NOTIFY_FILTER_0 {
                DeviceInterface: CM_NOTIFY_FILTER_0_0 {
                    ClassGuid: GUID_DEVINTERFACE_COMPORT,
                },
            },
            ..Default::default()
        };
        let mut handle = HCMNOTIFICATION::default();
        // SAFETY: filter and handle are valid for the call; the heap context remains stable.
        let result = unsafe {
            CM_Register_Notification(
                &filter,
                Some((&*context as *const SyncSender<()>).cast()),
                Some(changed),
                &mut handle,
            )
        };
        if result != CR_SUCCESS {
            return Err("COM notifications unavailable".into());
        }
        Ok(Self {
            handle,
            context: Some(context),
        })
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: registered handle; this runs on the worker, never within the callback.
        let result = unsafe { CM_Unregister_Notification(self.handle) };
        if result != CR_SUCCESS
            && let Some(context) = self.context.take()
        {
            // Fail safe: if Windows did not unregister, retain the tiny callback context.
            // The receiver is dropped on worker exit, so callbacks become no-ops.
            let _ = Box::leak(context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn native_metadata_scan_and_registration() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let _registration = Registration::new(tx).expect("COM notification registration");
        let inventory = enumerate().expect("present COM interface metadata");
        assert!(inventory.iter().all(|item| !item.path.is_empty()));
    }

    #[test]
    fn callback_coalesces_arrival_and_removal_without_blocking() {
        let (tx, rx) = mpsc::sync_channel(1);
        let context = (&tx as *const SyncSender<()>).cast();
        for action in [
            CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL,
            CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL,
        ] {
            // SAFETY: valid context lives through the synchronous test invocation.
            unsafe {
                changed(
                    HCMNOTIFICATION::default(),
                    context,
                    action,
                    std::ptr::null(),
                    0,
                )
            };
        }
        assert!(rx.try_recv().is_ok());
        assert!(rx.try_recv().is_err());
        // SAFETY: same valid context; non-interface action must not signal.
        unsafe {
            changed(
                HCMNOTIFICATION::default(),
                context,
                CM_NOTIFY_ACTION_DEVICECUSTOMEVENT,
                std::ptr::null(),
                0,
            )
        };
        assert!(rx.try_recv().is_err());
    }
}
