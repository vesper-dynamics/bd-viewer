//! Capture only the disposable bd-viewer virtual display, never the host.
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom},
    os::fd::AsFd,
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool},
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1 as frame, zwlr_screencopy_manager_v1 as manager,
};
#[derive(Default)]
struct State {
    globals: BTreeMap<String, (u32, u32)>,
    buffer: Option<(u32, u32, u32)>,
    ready: bool,
    failed: bool,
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
            s.globals.insert(interface, (name, version));
        }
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
                assert_eq!(
                    format,
                    wayland_client::WEnum::Value(wl_shm::Format::Argb8888)
                );
                s.buffer = Some((width, height, stride));
            }
            frame::Event::Ready { .. } => s.ready = true,
            frame::Event::Failed => s.failed = true,
            _ => {}
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(std::env::var("BD_VIEWER_CAPTURE").as_deref(), Ok("private"));
    assert_eq!(
        std::env::var("WAYLAND_DISPLAY").as_deref(),
        Ok("bd-dragon-1")
    );
    assert!(std::env::var("XDG_RUNTIME_DIR")?.starts_with("/tmp/bd-viewer-smoke."));
    let c = Connection::connect_to_env()?;
    let mut q = c.new_event_queue::<State>();
    let h = q.handle();
    let reg = c.display().get_registry(&h, ());
    let mut s = State::default();
    q.roundtrip(&mut s)?;
    macro_rules! bind {
        ($name:literal,$max:expr) => {{
            let (id, v) = s.globals[$name];
            reg.bind(id, v.min($max), &h, ())
        }};
    }
    let shm: wl_shm::WlShm = bind!("wl_shm", 1);
    let out: wl_output::WlOutput = bind!("wl_output", 2);
    let manager: manager::ZwlrScreencopyManagerV1 = bind!("zwlr_screencopy_manager_v1", 1);
    let frame = manager.capture_output(0, &out, &h, ());
    q.roundtrip(&mut s)?;
    let (w, height, stride) = s.buffer.ok_or("No buffer")?;
    assert_eq!(stride, w * 4);
    assert!(w <= 4096 && height <= 4096);
    let size = (stride * height) as usize;
    let mut file = tempfile::tempfile_in(std::env::var("XDG_RUNTIME_DIR")?)?;
    file.set_len(size as u64)?;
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
    c.flush()?;
    while !s.ready && !s.failed {
        q.blocking_dispatch(&mut s)?;
    }
    if !s.ready {
        return Err("capture failed".into());
    }
    file.seek(SeekFrom::Start(0))?;
    let mut pixels = Vec::new();
    file.read_to_end(&mut pixels)?;
    for p in pixels.as_chunks_mut::<4>().0 {
        let n = u32::from_ne_bytes([p[0], p[1], p[2], p[3]]);
        p.copy_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8, 255])
    }
    let image =
        image::RgbaImage::from_raw(w, height, pixels).ok_or("Invalid capture dimensions")?;
    let dest = std::env::args_os()
        .nth(1)
        .ok_or("Specify synthetic output path")?;
    image.save(dest)?;
    Ok(())
}
