//! Shell handoff for real files. Normal data frames only store references.
use super::{Item, Path, HWND};
use windows::{
    core::{Result, HSTRING},
    Win32::{
        Foundation::HWND as Window,
        System::{Com::*, Ole::*},
        UI::Shell::*,
    },
};

unsafe fn shell_item(path: &Path) -> Result<IShellItem> {
    SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)
}
pub unsafe fn register(hwnd: HWND, path: &Path) -> Result<()> {
    let target: IDropTarget = shell_item(path)?.BindToHandler(None, &BHID_SFUIObject)?;
    RegisterDragDrop(Window(hwnd), &target)
}
pub unsafe fn revoke(hwnd: HWND) {
    let _ = RevokeDragDrop(Window(hwnd));
}
#[derive(Default)]
pub struct Selection {
    pub rows: std::collections::BTreeSet<usize>,
    anchor: Option<usize>,
}
impl Selection {
    pub fn click(&mut self, hit: Option<usize>, ctrl: bool, shift: bool) {
        let Some(row) = hit else {
            *self = Self::default();
            return;
        };
        if shift {
            let from = *self.anchor.get_or_insert(row);
            if !ctrl {
                self.rows.clear();
            }
            self.rows.extend(from.min(row)..=from.max(row));
        } else {
            self.anchor = Some(row);
            if ctrl {
                if !self.rows.insert(row) {
                    self.rows.remove(&row);
                }
            } else if !self.rows.contains(&row) {
                self.rows.clear();
                self.rows.insert(row);
            }
        }
    }
}
struct IdList(*mut Common::ITEMIDLIST);
impl Drop for IdList {
    fn drop(&mut self) {
        unsafe {
            CoTaskMemFree(Some(self.0.cast()));
        }
    }
}
unsafe fn transfer(paths: &[std::path::PathBuf]) -> Result<IDataObject> {
    if paths.is_empty() {
        return Err(windows::core::Error::from(
            windows::Win32::Foundation::E_INVALIDARG,
        ));
    }
    if let [path] = paths {
        return shell_item(path)?.BindToHandler(None, &BHID_DataObject);
    }
    let ids = paths
        .iter()
        .map(|p| SHGetIDListFromObject(&shell_item(p)?).map(IdList))
        .collect::<Result<Vec<_>>>()?;
    let ptrs = ids.iter().map(|v| v.0.cast_const()).collect::<Vec<_>>();
    let array = SHCreateShellItemArrayFromIDLists(&ptrs)?;
    array.BindToHandler(None, &BHID_DataObject)
}
pub unsafe fn export(hwnd: HWND, paths: &[std::path::PathBuf]) -> Result<()> {
    let data = transfer(paths)?;
    SHDoDragDrop(Window(hwnd), &data, None, DROPEFFECT_COPY | DROPEFFECT_LINK)?;
    Ok(())
}
pub unsafe fn recycle(hwnd: HWND, path: &Path) -> Result<bool> {
    let item = shell_item(path)?;
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
    op.SetOwnerWindow(Window(hwnd))?;
    op.SetOperationFlags(FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING | FOF_ALLOWUNDO)?;
    op.DeleteItem(&item, None)?;
    op.PerformOperations()?;
    Ok(!op.GetAnyOperationsAborted()?.as_bool())
}
pub fn size(i: &Item) -> String {
    if i.dir {
        return "文件夹".into();
    }
    match i.bytes {
        n if n >= 1 << 30 => format!("{:.1} GB", n as f64 / 1073741824.),
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / 1048576.),
        n if n >= 1024 => format!("{} KB", n.div_ceil(1024)),
        n => format!("{n} B"),
    }
}
pub fn date(stamp: u64) -> String {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        Storage::FileSystem::FileTimeToLocalFileTime,
        System::Time::FileTimeToSystemTime,
    };
    unsafe {
        let ft = FILETIME {
            dwLowDateTime: stamp as _,
            dwHighDateTime: (stamp >> 32) as _,
        };
        let mut local: FILETIME = std::mem::zeroed();
        let mut st: SYSTEMTIME = std::mem::zeroed();
        if stamp == 0
            || FileTimeToLocalFileTime(&ft, &mut local) == 0
            || FileTimeToSystemTime(&local, &mut st) == 0
        {
            return String::new();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
        )
    }
}
pub fn sort(indices: &mut [usize], items: &[Item], f: &super::Frame) {
    indices.sort_by_cached_key(|&n| {
        let i = &items[n];
        let num = match f.portal_sort {
            1 => i.bytes,
            2 => i.modified,
            _ => 0,
        };
        let ext = if f.portal_sort == 3 {
            i.path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
        } else {
            String::new()
        };
        (num, ext, i.title.to_lowercase())
    });
    if f.descending {
        indices.reverse()
    }
    if f.folders_first {
        indices.sort_by_key(|&n| !items[n].dir)
    }
}
#[test]
fn details_order() {
    let items = [
        Item {
            dir: true,
            ..Default::default()
        },
        Item {
            bytes: 1025,
            ..Default::default()
        },
        Item {
            bytes: 5000,
            ..Default::default()
        },
    ];
    let mut ids = [0, 1, 2];
    sort(
        &mut ids,
        &items,
        &super::Frame {
            portal_sort: 1,
            descending: true,
            folders_first: true,
            ..Default::default()
        },
    );
    assert_eq!(ids, [0, 2, 1]);
    assert_eq!(size(&items[1]), "2 KB");
    assert!(date(0).is_empty());
}
pub unsafe fn verify(hwnd: HWND) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    let ok = register(hwnd, dir).is_ok();
    if ok {
        revoke(hwnd)
    }
    ok && transfer(&[exe]).is_ok()
}
pub unsafe fn copy_reference(
    source: &Path,
    root: &Path,
) -> std::result::Result<std::path::PathBuf, String> {
    use windows::core::Interface;
    let dir = root.join("links");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let is_link = source
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"));
    let stem = if is_link {
        source.file_stem()
    } else {
        source.file_name()
    }
    .unwrap_or_default()
    .to_string_lossy();
    let ext = if is_link {
        source.extension().unwrap().to_string_lossy().into_owned()
    } else {
        "lnk".into()
    };
    let dest = (1..=10000)
        .map(|n| {
            if n == 1 {
                dir.join(format!("{stem}.{ext}"))
            } else {
                dir.join(format!("{stem} ({n}).{ext}"))
            }
        })
        .find(|p| !p.exists())
        .ok_or("同名快捷方式过多")?;
    if is_link {
        let mut src = std::fs::File::open(source).map_err(|e| e.to_string())?;
        let mut dst = std::fs::File::create_new(&dest).map_err(|e| e.to_string())?;
        std::io::copy(&mut src, &mut dst).map_err(|e| e.to_string())?;
    } else {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(&HSTRING::from(source.as_os_str()))
            .map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        file.Save(&HSTRING::from(dest.as_os_str()), true)
            .map_err(|e| e.to_string())?;
    }
    Ok(dest)
}
#[test]
fn independent_links() {
    unsafe {
        let _ = OleInitialize(None);
        let root = std::env::temp_dir().join(format!(
            "rustframes-link-{}-{}",
            std::process::id(),
            super::now()
        ));
        let src = std::env::current_exe().unwrap();
        let a = copy_reference(&src, &root).unwrap();
        let b = copy_reference(&a, &root).unwrap();
        assert_ne!(a, b);
        let data = transfer(&[a.clone(), b.clone()]).unwrap();
        let format = FORMATETC {
            cfFormat: 15,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        let mut medium = data.GetData(&format).unwrap();
        let count = DragQueryFileW(HDROP(medium.u.hGlobal.0), u32::MAX, None);
        ReleaseStgMedium(&mut medium);
        assert_eq!(count, 2);
        drop(data);
        assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
        assert!(src.exists());
        std::fs::remove_file(a).unwrap();
        std::fs::remove_file(b).unwrap();
        std::fs::remove_dir(root.join("links")).unwrap();
        std::fs::remove_dir(root).unwrap();
        OleUninitialize()
    }
}
#[test]
fn click_and_range_selection() {
    let mut selection = Selection::default();
    selection.click(Some(3), false, false);
    selection.click(Some(5), true, false);
    selection.click(Some(7), true, true);
    assert_eq!(selection.rows, [3, 5, 6, 7].into());
    selection.click(Some(6), true, false);
    assert_eq!(selection.rows, [3, 5, 7].into());
    selection.click(Some(4), false, true);
    assert_eq!(selection.rows, [4, 5, 6].into());
    selection.click(None, false, false);
    assert!(selection.rows.is_empty());
}
