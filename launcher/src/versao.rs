//! Versão de um executável, lida do recurso de versão do Windows (a mesma que aparece em Propriedades → Detalhes).

use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows_core::{HSTRING, w};

/// `2.5.3` (o quarto número só aparece se não for zero).
pub fn do_arquivo(path: &Path) -> Option<String> {
    let file = HSTRING::from(path.as_os_str());
    // SAFETY: `data` tem o tamanho que o Windows pediu e só é lido por ele; a estrutura fixa é conferida (existe e
    // tem tamanho suficiente) antes de ser lida, e é lida sem supor alinhamento.
    let [a, b, c, d] = unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).ok()?;
        let mut info: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut length = 0u32;
        if !VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut info, &mut length).as_bool()
            || info.is_null()
            || (length as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = std::ptr::read_unaligned(info as *const VS_FIXEDFILEINFO);
        let (ms, ls) = (info.dwFileVersionMS, info.dwFileVersionLS);
        [ms >> 16, ms & 0xffff, ls >> 16, ls & 0xffff]
    };
    Some(if d == 0 { format!("{a}.{b}.{c}") } else { format!("{a}.{b}.{c}.{d}") })
}
