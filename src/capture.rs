//! Explicit screenshot of the selected Baby Dragon Wayland output. No implicit
//! display discovery, host fallback, overwrite, capture service or persistence.
use image::{ImageEncoder, RgbaImage};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Read, Seek, SeekFrom},
    os::{fd::AsFd, unix::fs::FileTypeExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    protocol::{wl_buffer, wl_callback, wl_output, wl_registry, wl_shm, wl_shm_pool},
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1 as frame, zwlr_screencopy_manager_v1 as manager,
};

fn valid_display(name: &str) -> bool {
    name.strip_prefix("bd-dragon-")
        .and_then(|s| s.parse::<u8>().ok().map(|n| (n, s)))
        .is_some_and(|(n, s)| (1..32).contains(&n) && n.to_string() == s)
}
fn selector() -> Result<PathBuf, String> {
    let name = std::env::var("WAYLAND_DISPLAY")
        .map_err(|_| "Explicit Baby Dragon WAYLAND_DISPLAY is required")?;
    if !valid_display(&name) || std::env::var_os("WAYLAND_SOCKET").is_some() {
        return Err("Capture requires an explicit bd-dragon-1…31 display; no host fallback".into());
    }
    let runtime =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?);
    if !runtime.is_absolute()
        || !fs::symlink_metadata(runtime.join(&name)).is_ok_and(|m| m.file_type().is_socket())
    {
        return Err("Selected Baby Dragon Wayland socket unavailable".into());
    }
    Ok(runtime)
}
#[derive(Default)]
struct State {
    globals: BTreeMap<String, (u32, u32)>,
    outputs: Vec<(u32, u32)>,
    synced: bool,
    buffer: Option<(u32, u32, u32)>,
    invalid_buffer: bool,
    ready: bool,
    failed: bool,
    inverted: bool,
}
impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "wl_output" {
                s.outputs.push((name, version));
            }
            s.globals.insert(interface, (name, version));
        }
    }
}
impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.synced = true;
    }
}
delegate_noop!(State:ignore wl_output::WlOutput);
delegate_noop!(State:ignore wl_shm::WlShm);
delegate_noop!(State:ignore wl_shm_pool::WlShmPool);
delegate_noop!(State:ignore wl_buffer::WlBuffer);
delegate_noop!(State:ignore manager::ZwlrScreencopyManagerV1);
impl Dispatch<frame::ZwlrScreencopyFrameV1, ()> for State {
    fn event(
        s: &mut Self,
        _: &frame::ZwlrScreencopyFrameV1,
        event: frame::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            frame::Event::Buffer {
                format,
                width,
                height,
                stride,
            } => {
                if format == wayland_client::WEnum::Value(wl_shm::Format::Argb8888) {
                    s.buffer = Some((width, height, stride));
                } else {
                    s.invalid_buffer = true;
                }
            }
            frame::Event::Flags {
                flags: wayland_client::WEnum::Value(flags),
            } => s.inverted = flags.contains(frame::Flags::YInvert),
            frame::Event::Ready { .. } => s.ready = true,
            frame::Event::Failed => s.failed = true,
            _ => {}
        }
    }
}
fn until(
    queue: &mut EventQueue<State>,
    s: &mut State,
    done: impl Fn(&State) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        queue.dispatch_pending(s).map_err(|e| e.to_string())?;
        if done(s) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("Capture protocol timed out".into());
        }
        queue.flush().map_err(|e| e.to_string())?;
        if let Some(guard) = queue.prepare_read() {
            let mut fds = [PollFd::from_borrowed_fd(
                guard.connection_fd(),
                PollFlags::IN,
            )];
            let time = Timespec {
                tv_sec: 0,
                tv_nsec: 100_000_000,
            };
            if poll(&mut fds, Some(&time)).map_err(|e| e.to_string())? > 0 {
                guard.read().map_err(|e| e.to_string())?;
            }
        }
    }
}
fn grab(runtime: &Path) -> Result<RgbaImage, String> {
    let c = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let mut q = c.new_event_queue::<State>();
    let h = q.handle();
    let reg = c.display().get_registry(&h, ());
    c.display().sync(&h, ());
    let mut s = State::default();
    until(&mut q, &mut s, |s| s.synced)?;
    if s.outputs.len() != 1 {
        return Err("Capture requires exactly one advertised output".into());
    }
    macro_rules! bind {
        ($name:literal,$max:expr) => {{
            let (id, v) = s
                .globals
                .get($name)
                .copied()
                .ok_or(concat!("Capture protocol missing: ", $name))?;
            reg.bind(id, v.min($max), &h, ())
        }};
    }
    let shm: wl_shm::WlShm = bind!("wl_shm", 1);
    let out: wl_output::WlOutput = bind!("wl_output", 2);
    let manager: manager::ZwlrScreencopyManagerV1 = bind!("zwlr_screencopy_manager_v1", 1);
    let frame = manager.capture_output(0, &out, &h, ());
    until(&mut q, &mut s, |s| {
        s.buffer.is_some() || s.failed || s.invalid_buffer
    })?;
    let (w, height, stride) = s
        .buffer
        .ok_or("Capture failed or unsupported buffer format")?;
    let tight = w.checked_mul(4).ok_or("Capture stride overflow")?;
    let size = stride.checked_mul(height).ok_or("Capture size overflow")?;
    if w == 0
        || height == 0
        || w > 8192
        || height > 8192
        || u64::from(w) * u64::from(height) > 32_000_000
        || stride < tight
        || size > 128 * 1024 * 1024
    {
        return Err("Capture exceeds supported dimensions or memory".into());
    }
    let mut file = tempfile::tempfile_in(runtime).map_err(|e| e.to_string())?;
    file.set_len(u64::from(size)).map_err(|e| e.to_string())?;
    let pool = shm.create_pool(file.as_fd(), size as i32, &h, ());
    let buffer = pool.create_buffer(
        0,
        w as i32,
        height as i32,
        stride as i32,
        wl_shm::Format::Argb8888,
        &h,
        (),
    );
    frame.copy(&buffer);
    until(&mut q, &mut s, |s| s.ready || s.failed)?;
    if !s.ready {
        return Err("Compositor refused capture".into());
    }
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut raw = vec![0; size as usize];
    file.read_exact(&mut raw).map_err(|e| e.to_string())?;
    let mut pixels = Vec::with_capacity((tight * height) as usize);
    for i in 0..height {
        let row = if s.inverted { height - i - 1 } else { i };
        let start = (row * stride) as usize;
        for p in raw[start..start + tight as usize].as_chunks::<4>().0 {
            let n = u32::from_ne_bytes(*p);
            pixels.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8, 255]);
        }
    }
    RgbaImage::from_raw(w, height, pixels).ok_or("Invalid capture dimensions".into())
}
fn destination(path: &Path) -> Result<&Path, String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err("Capture requires a new .png destination".into());
    }
    match fs::symlink_metadata(path) {
        Ok(_) => return Err("Destination already exists; capture will not overwrite".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new(".")))
}
pub fn capture_to(path: &Path) -> Result<(), String> {
    let parent = destination(path)?;
    let runtime = selector()?;
    let image = grab(&runtime)?;
    let (w, h) = image.dimensions();
    let mut output = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    image::codecs::png::PngEncoder::new(output.as_file_mut())
        .write_image(image.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    if output
        .as_file()
        .metadata()
        .map_err(|e| e.to_string())?
        .len()
        > 64 * 1024 * 1024
    {
        return Err("Encoded screenshot exceeds the viewer's 64 MiB limit".into());
    }
    output.as_file().sync_all().map_err(|e| e.to_string())?;
    output
        .persist_noclobber(path)
        .map_err(|e| format!("Cannot create new screenshot: {e}"))?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_selector_and_no_overwrite() {
        assert!(valid_display("bd-dragon-1"));
        assert!(valid_display("bd-dragon-31"));
        for name in [
            "wayland-0",
            "bd-dragon-0",
            "bd-dragon-32",
            "bd-dragon-01",
            "/tmp/bd-dragon-1",
            "bd-dragon-1/..",
        ] {
            assert!(!valid_display(name));
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("existing.png");
        fs::write(&path, b"fixture").unwrap();
        assert!(capture_to(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"fixture");
        assert!(destination(&dir.path().join("wrong.jpg")).is_err());
    }
}
