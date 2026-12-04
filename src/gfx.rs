// Image buffer (`BgraImage` in premultiplied BGRA32, matching Qt's `QImage::Format_ARGB32_Premultiplied`),
// dominant album/wallpaper color extraction, box blur, and Win32 Shell icons & thumbnails.

use crate::store::{to_wide, to_wide_str};
use crate::theme::Color;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DeleteObject, DIB_RGB_COLORS, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHParseDisplayName,
    SHFILEINFOW, SHGFI_ICON, SHGFI_PIDL, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// Premultiplied BGRA32 image in CPU memory, matching `QImage::Format_ARGB32_Premultiplied` on x86_64.
#[derive(Clone, Debug)]
pub struct BgraImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>, // B, G, R, A (premultiplied)
}

impl BgraImage {
    pub fn from_rgba8(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() < (width as usize * height as usize * 4) {
            return None;
        }
        let mut data = vec![0u8; (width * height * 4) as usize];
        for i in 0..(width * height) as usize {
            let r = rgba[i * 4] as u32;
            let g = rgba[i * 4 + 1] as u32;
            let b = rgba[i * 4 + 2] as u32;
            let a = rgba[i * 4 + 3] as u32;
            data[i * 4] = ((b * a + 127) / 255) as u8;
            data[i * 4 + 1] = ((g * a + 127) / 255) as u8;
            data[i * 4 + 2] = ((r * a + 127) / 255) as u8;
            data[i * 4 + 3] = a as u8;
        }
        Some(Self {
            width,
            height,
            data,
        })
    }

    pub fn from_dynamic(img: &DynamicImage, max_width: Option<u32>) -> Option<Self> {
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let resized = if let Some(mw) = max_width {
            if w > mw {
                let nh = ((h as u64 * mw as u64) / w as u64).max(1) as u32;
                img.resize_exact(mw, nh, FilterType::Triangle)
            } else {
                img.clone()
            }
        } else {
            img.clone()
        };
        let rgba = resized.to_rgba8();
        Self::from_rgba8(rgba.width(), rgba.height(), rgba.as_raw())
    }

    pub fn from_bytes(bytes: &[u8], max_width: Option<u32>) -> Option<Self> {
        let img = image::load_from_memory(bytes).ok()?;
        Self::from_dynamic(&img, max_width)
    }

    /// Fast 3-pass separable box blur approximating Gaussian blur (for ambient album art & NSFW blur).
    pub fn blurred(&self, radius: u32) -> Self {
        if radius == 0 || self.width < 2 || self.height < 2 {
            return self.clone();
        }
        let (w, h, mut src) = if self.width > 200 && radius >= 8 {
            let nw = (self.width / 2).max(1);
            let nh = (self.height / 2).max(1);
            let mut half = vec![0u8; (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    let si = ((y * 2 * self.width + x * 2) * 4) as usize;
                    let di = ((y * nw + x) * 4) as usize;
                    half[di..di + 4].copy_from_slice(&self.data[si..si + 4]);
                }
            }
            (nw as usize, nh as usize, half)
        } else {
            (self.width as usize, self.height as usize, self.data.clone())
        };

        let r = (if w < self.width as usize {
            (radius / 2).max(1)
        } else {
            radius
        } as usize)
            .min(w.min(h) / 2)
            .max(1);

        let mut dst = vec![0u8; w * h * 4];
        for _ in 0..3 {
            box_blur_h(&src, &mut dst, w, h, r);
            box_blur_v(&dst, &mut src, w, h, r);
        }
        Self {
            width: w as u32,
            height: h as u32,
            data: src,
        }
    }

    /// Saturation-weighted average dominant color (`IslandWindow.ArtAccent`).
    pub fn art_accent(&self) -> Color {
        if self.width == 0 || self.height == 0 {
            return Color::WHITE;
        }
        let mut r_sum = 0.0f64;
        let mut g_sum = 0.0f64;
        let mut b_sum = 0.0f64;
        let mut w_sum = 0.0f64;
        for gy in 0..12u32 {
            let sy = ((gy * self.height) / 12).min(self.height - 1);
            for gx in 0..12u32 {
                let sx = ((gx * self.width) / 12).min(self.width - 1);
                let idx = ((sy * self.width + sx) * 4) as usize;
                let a = self.data[idx + 3] as f64;
                if a < 8.0 {
                    continue;
                }
                let scale = 255.0 / a;
                let b = (self.data[idx] as f64 * scale).min(255.0);
                let g = (self.data[idx + 1] as f64 * scale).min(255.0);
                let r = (self.data[idx + 2] as f64 * scale).min(255.0);
                let mx = r.max(g).max(b);
                let mn = r.min(g).min(b);
                let sat = if mx < 1.0 { 0.0 } else { (mx - mn) / mx };
                let wt = sat * sat * (mx / 255.0) + 0.01;
                r_sum += r * wt;
                g_sum += g * wt;
                b_sum += b * wt;
                w_sum += wt;
            }
        }
        if w_sum <= 1e-6 {
            return Color::WHITE;
        }
        let r = r_sum / w_sum;
        let g = g_sum / w_sum;
        let b = b_sum / w_sum;
        let m = r.max(g).max(b);
        if m < 1.0 {
            return Color::WHITE;
        }
        let kk = 240.0 / m;
        let clamp_c = |x: f64| (x * kk).clamp(70.0, 255.0).round() as u8;
        Color::rgb(clamp_c(r), clamp_c(g), clamp_c(b))
    }

    /// 36-hue-bucket dominant wallpaper seed (`WallpaperService.CurrentSeed`).
    pub fn wallpaper_seed(&self) -> Color {
        let mut buckets = [0.0f64; 36];
        let mut sums = [[0.0f64; 3]; 36];
        for px in self.data.chunks_exact(4) {
            let a = px[3] as f64;
            if a < 16.0 {
                continue;
            }
            let sc = 255.0 / a;
            let c = Color::rgb(
                (px[2] as f64 * sc).min(255.0) as u8,
                (px[1] as f64 * sc).min(255.0) as u8,
                (px[0] as f64 * sc).min(255.0) as u8,
            );
            let (hh, s, l) = c.to_hsl();
            let wgt = s * (1.0 - (l - 0.5).abs() * 2.0).max(0.0);
            let bkt = ((hh * 36.0) as usize) % 36;
            buckets[bkt] += wgt;
            sums[bkt][0] += c.r as f64 * wgt;
            sums[bkt][1] += c.g as f64 * wgt;
            sums[bkt][2] += c.b as f64 * wgt;
        }
        let mut best = 0usize;
        for i in 1..36 {
            if buckets[i] > buckets[best] {
                best = i;
            }
        }
        if buckets[best] > 0.01 {
            Color::rgb(
                (sums[best][0] / buckets[best]).round() as u8,
                (sums[best][1] / buckets[best]).round() as u8,
                (sums[best][2] / buckets[best]).round() as u8,
            )
        } else {
            Color::hex("#5b7cfa")
        }
    }
}

fn box_blur_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let diam = (2 * r + 1) as u32;
    for y in 0..h {
        let row = y * w;
        let mut acc = [0u32; 4];
        for k in 0..=r {
            let p = &src[(row + k.min(w - 1)) * 4..];
            for c in 0..4 {
                acc[c] += p[c] as u32;
            }
        }
        for _ in 1..=r {
            let p = &src[row * 4..];
            for c in 0..4 {
                acc[c] += p[c] as u32;
            }
        }
        for x in 0..w {
            let out = &mut dst[(row + x) * 4..];
            for c in 0..4 {
                out[c] = (acc[c] / diam) as u8;
            }
            let add_x = (x + r + 1).min(w - 1);
            let sub_x = x.saturating_sub(r);
            let p_add = &src[(row + add_x) * 4..];
            let p_sub = &src[(row + sub_x) * 4..];
            for c in 0..4 {
                acc[c] = acc[c] + p_add[c] as u32 - p_sub[c] as u32;
            }
        }
    }
}

fn box_blur_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let diam = (2 * r + 1) as u32;
    for x in 0..w {
        let mut acc = [0u32; 4];
        for k in 0..=r {
            let p = &src[(k.min(h - 1) * w + x) * 4..];
            for c in 0..4 {
                acc[c] += p[c] as u32;
            }
        }
        for _ in 1..=r {
            let p = &src[x * 4..];
            for c in 0..4 {
                acc[c] += p[c] as u32;
            }
        }
        for y in 0..h {
            let out = &mut dst[(y * w + x) * 4..];
            for c in 0..4 {
                out[c] = (acc[c] / diam) as u8;
            }
            let add_y = (y + r + 1).min(h - 1);
            let sub_y = y.saturating_sub(r);
            let p_add = &src[(add_y * w + x) * 4..];
            let p_sub = &src[(sub_y * w + x) * 4..];
            for c in 0..4 {
                acc[c] = acc[c] + p_add[c] as u32 - p_sub[c] as u32;
            }
        }
    }
}

#[repr(C)]
struct Bmi32 {
    h: BITMAPINFOHEADER,
    extra: [u32; 4],
}

unsafe fn hbitmap_to_bgra(hbm: HBITMAP, fix_zero_alpha: bool) -> Option<BgraImage> {
    if hbm.0.is_null() {
        return None;
    }
    let mut bm = BITMAP::default();
    if GetObjectW(
        HGDIOBJ(hbm.0),
        size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut _ as *mut c_void),
    ) == 0
    {
        return None;
    }
    let w = bm.bmWidth;
    let h = bm.bmHeight.abs();
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut bmi = Bmi32 {
        h: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        extra: [0; 4],
    };
    let hdc = GetDC(HWND::default());
    let lines = GetDIBits(
        hdc,
        hbm,
        0,
        h as u32,
        Some(px.as_mut_ptr() as *mut c_void),
        &mut bmi as *mut _ as *mut BITMAPINFO,
        DIB_RGB_COLORS,
    );
    ReleaseDC(HWND::default(), hdc);
    if lines != h {
        return None;
    }

    let any_alpha = px.chunks_exact(4).any(|c| c[3] != 0);
    if !any_alpha && fix_zero_alpha {
        for c in px.chunks_exact_mut(4) {
            c[3] = 255;
        }
    } else {
        for c in px.chunks_exact_mut(4) {
            let a = c[3] as u32;
            c[0] = ((c[0] as u32 * a + 127) / 255) as u8;
            c[1] = ((c[1] as u32 * a + 127) / 255) as u8;
            c[2] = ((c[2] as u32 * a + 127) / 255) as u8;
        }
    }
    Some(BgraImage {
        width: w as u32,
        height: h as u32,
        data: px,
    })
}

unsafe fn hicon_to_bgra(hicon: HICON) -> Option<BgraImage> {
    if hicon.0.is_null() {
        return None;
    }
    let mut ii = ICONINFO::default();
    if GetIconInfo(hicon, &mut ii).is_err() {
        let _ = DestroyIcon(hicon);
        return None;
    }
    let img = if !ii.hbmColor.0.is_null() {
        hbitmap_to_bgra(ii.hbmColor, true)
    } else {
        None
    };
    if !ii.hbmColor.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
    }
    if !ii.hbmMask.0.is_null() {
        let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
    }
    let _ = DestroyIcon(hicon);
    img
}

pub fn file_icon(path: &Path) -> Option<BgraImage> {
    unsafe {
        let wide = to_wide(path);
        let mut fi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut fi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON,
        );
        if res == 0 || fi.hIcon.0.is_null() {
            None
        } else {
            hicon_to_bgra(fi.hIcon)
        }
    }
}

pub fn shell_icon(parsing_name: &str) -> Option<BgraImage> {
    unsafe {
        let wide = to_wide_str(parsing_name);
        let mut pidl = std::ptr::null_mut();
        let mut sfgao = 0u32;
        if SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, Some(&mut sfgao)).is_err()
            || pidl.is_null()
        {
            return None;
        }
        let mut fi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(pidl as *const u16),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut fi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_PIDL,
        );
        CoTaskMemFree(Some(pidl as *const c_void));
        if res == 0 || fi.hIcon.0.is_null() {
            None
        } else {
            hicon_to_bgra(fi.hIcon)
        }
    }
}

pub fn shell_thumb(path_or_parsing: &str, size: i32) -> Option<BgraImage> {
    unsafe {
        let wide = to_wide_str(path_or_parsing);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let hbm = factory
            .GetImage(SIZE { cx: size, cy: size }, SIIGBF_RESIZETOFIT)
            .ok()?;
        let out = hbitmap_to_bgra(hbm, true);
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        out
    }
}
