//! Pro widgets. No dynamic libraries or downloaded code.
use super::*;
pub fn calc(text: &str) -> Option<f64> {
    fn expr(p: &mut &[u8], min: u8) -> Option<f64> {
        let mut a = match *p.first()? {
            b'(' => {
                *p = &p[1..];
                let x = expr(p, 0)?;
                *p = p.strip_prefix(b")")?;
                x
            }
            b'-' => {
                *p = &p[1..];
                -expr(p, 3)?
            }
            b'+' => {
                *p = &p[1..];
                expr(p, 3)?
            }
            _ => {
                let n = p
                    .iter()
                    .take_while(|x| x.is_ascii_digit() || **x == b'.')
                    .count();
                let x = std::str::from_utf8(&p[..n]).ok()?.parse::<f64>().ok()?;
                *p = &p[n..];
                x
            }
        };
        while let Some(&op) = p.first() {
            let priority = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                _ => break,
            };
            if priority < min {
                break;
            }
            *p = &p[1..];
            let b = expr(p, priority + 1)?;
            a = match op {
                b'+' => a + b,
                b'-' => a - b,
                b'*' => a * b,
                _ => a / b,
            };
        }
        a.is_finite().then_some(a)
    }
    if text.len() > 128 {
        return None;
    }
    let normalized = text.replace('×', "*").replace('÷', "/").replace(' ', "");
    let mut bytes = normalized.as_bytes();
    let x = expr(&mut bytes, 0)?;
    bytes.is_empty().then_some(x)
}
pub fn addresses() -> String {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    unsafe {
        let mut size = 0;
        GetIpAddrTable(null_mut(), &mut size, 0);
        if size < 8 || size > 1024 * 1024 {
            return "暂无 IPv4 地址".into();
        }
        let mut buf = vec![0u32; size.div_ceil(4) as usize];
        let table = buf.as_mut_ptr() as *mut MIB_IPADDRTABLE;
        if GetIpAddrTable(table, &mut size, 1) != 0 {
            return "无法读取网络接口".into();
        }
        let n = (*table).dwNumEntries as usize;
        if n > (buf.len() * 4 - 4) / std::mem::size_of::<MIB_IPADDRROW_XP>() {
            return "网络接口已变更".into();
        }
        let rows = std::slice::from_raw_parts(
            std::ptr::addr_of!((*table).table).cast::<MIB_IPADDRROW_XP>(),
            n,
        );
        let ips = rows
            .iter()
            .map(|r| std::net::Ipv4Addr::from(r.dwAddr.to_ne_bytes()))
            .filter(|a| !a.is_loopback() && !a.is_unspecified())
            .map(|a| a.to_string())
            .collect::<Vec<_>>();
        if ips.is_empty() {
            "暂无 IPv4 地址".into()
        } else {
            ips.join("\n")
        }
    }
}
pub fn level() -> String {
    use windows::Win32::Media::Audio::{Endpoints::IAudioMeterInformation, *};
    unsafe fn peak() -> windows::core::Result<f32> {
        let enumerator: IMMDeviceEnumerator = windows::Win32::System::Com::CoCreateInstance(
            &MMDeviceEnumerator,
            None,
            windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
        )?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let meter: IAudioMeterInformation =
            device.Activate(windows::Win32::System::Com::CLSCTX_ALL, None)?;
        meter.GetPeakValue()
    }
    match unsafe { peak() } {
        Ok(x) => {
            let x = x.clamp(0., 1.);
            format!(
                "输出峰值   {:.0}%\n{}",
                100. * x,
                "▮".repeat((24. * x).round() as _)
            )
        }
        Err(_) => "无可用的音频输出".into(),
    }
}
pub fn pictures(root: &Path) -> Vec<PathBuf> {
    if !root.is_absolute() || root.to_string_lossy().starts_with(r"\\") {
        return vec![];
    }
    let mut list = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .take(8192)
        .filter(|p| {
            p.extension().is_some_and(|e| {
                matches!(
                    e.to_string_lossy().to_ascii_lowercase().as_str(),
                    "png" | "jpg" | "jpeg" | "bmp"
                )
            }) && fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() < 32 * 1024 * 1024)
        })
        .take(2048)
        .collect::<Vec<_>>();
    list.sort();
    list
}
#[test]
fn arithmetic() {
    assert_eq!(calc("-(3 + 2) × 4 ÷ 2"), Some(-10.));
    assert_eq!(calc("1+2*3"), Some(7.));
    for bad in ["(1+2", "1/0", "0/0", "4x", ""] {
        assert_eq!(calc(bad), None)
    }
}
