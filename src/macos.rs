use crate::metrics::Sample;
use core_foundation::{
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    string::CFString,
};
use std::ffi::CString;
use system_configuration_sys::dynamic_store::SCDynamicStoreCopyValue;

fn primary(key: &str) -> Option<String> {
    let path = CFString::new(key);
    // SAFETY: a null store requests a temporary session. Copy returns an
    // owned property list or null if the store or key is unavailable.
    let raw = unsafe { SCDynamicStoreCopyValue(std::ptr::null(), path.as_concrete_TypeRef()) };
    if raw.is_null() {
        return None;
    }
    let dict = unsafe { CFType::wrap_under_create_rule(raw) }.downcast_into::<CFDictionary>()?;
    let key = CFString::new("PrimaryInterface");
    let value = dict.find(key.as_CFTypeRef())?;
    // SAFETY: the system property list owns this CF object while dict is alive.
    let object = unsafe { CFType::wrap_under_get_rule(*value) };
    Some(object.downcast_into::<CFString>()?.to_string())
}

pub fn sample() -> Option<Sample> {
    let name =
        primary("State:/Network/Global/IPv4").or_else(|| primary("State:/Network/Global/IPv6"))?;
    let device = CString::new(name.as_str()).ok()?;
    // SAFETY: device is a valid NUL-terminated interface name.
    let index = unsafe { libc::if_nametoindex(device.as_ptr()) };
    if index == 0 {
        return None;
    }

    // IFLIST2 starts with the requested interface's 64-bit statistics.
    let mut mib = [
        libc::CTL_NET,
        libc::PF_ROUTE,
        0,
        0,
        libc::NET_RT_IFLIST2,
        index as i32,
    ];
    let mut buf = [0u8; 8192];
    let mut len = buf.len();
    // SAFETY: sysctl writes at most len bytes to buf. Check size before
    // copying the potentially unaligned header, which contains only numbers.
    let header = unsafe {
        if libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as _,
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
            || len < size_of::<libc::if_msghdr2>()
        {
            return None;
        }
        buf.as_ptr().cast::<libc::if_msghdr2>().read_unaligned()
    };
    if header.ifm_type as i32 != libc::RTM_IFINFO2 || header.ifm_index as u32 != index {
        return None;
    }
    Some(Sample {
        name,
        rx: header.ifm_data.ifi_ibytes,
        tx: header.ifm_data.ifi_obytes,
    })
}

#[test]
fn missing_network_state_is_unavailable() {
    assert_eq!(primary("State:/Network/Global/boodo-missing"), None);
}
