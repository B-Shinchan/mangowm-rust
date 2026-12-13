use super::{Desktop, Gamma, Output, Ramps, Screen, read_table};
use crate::protocols::ClientState;
use smithay::{
    output::{PhysicalProperties, Subpixel},
    reexports::wayland_server::Display,
};
use std::{
    io::Write,
    os::{fd::AsFd, unix::net::UnixStream},
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_output, wl_registry},
};
use wayland_protocols_wlr::gamma_control::v1::client::{
    zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1 as Manager,
    zwlr_gamma_control_v1::{self as control, ZwlrGammaControlV1 as Control},
};

#[derive(Default)]
struct Probe(Vec<(usize, Option<u32>)>);
delegate_noop!(Probe: ignore wl_output::WlOutput);
delegate_noop!(Probe: ignore Manager);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Probe {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<Control, usize> for Probe {
    fn event(
        s: &mut Self,
        _: &Control,
        e: control::Event,
        id: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.0.push((
            *id,
            match e {
                control::Event::GammaSize { size } => Some(size),
                control::Event::Failed => None,
                _ => unreachable!(),
            },
        ));
    }
}
fn output() -> Output {
    Output::new(
        "test".into(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "test".into(),
            model: "test".into(),
        },
    )
}
const ORIGINAL: [u16; 2] = [0, 65535];
fn screen(tx: mpsc::Sender<Ramps>) -> Screen {
    Screen {
        output: output(),
        original: std::array::from_fn(|_| ORIGINAL.to_vec()),
        apply: Box::new(move |table| {
            tx.send(table.clone()).unwrap();
            Ok(())
        }),
        owner: None,
        pending: None,
        paused: false,
        changed: false,
    }
}
#[test]
fn tables_require_exactly_three_complete_channels() {
    for len in [0, 11, 13] {
        let file = tempfile::tempfile().unwrap();
        file.set_len(len).unwrap();
        assert!(read_table(file, 2).is_err());
    }
    let (read, _write) = rustix::pipe::pipe().unwrap();
    assert!(read_table(read.into(), 2).is_err());
}

#[test]
fn pause_restores_then_resume_applies_only_latest_request() {
    let (tx, rx) = mpsc::channel();
    let mut state = Gamma(vec![screen(tx)]);
    let output = state.0[0].output.clone();
    state.0[0].pending = Some([vec![1, 2], vec![3, 4], vec![5, 6]]);
    state.0[0].update();
    assert_eq!(rx.try_recv().unwrap()[0], [1, 2]);
    state.pause();
    assert_eq!(rx.try_recv().unwrap()[0], ORIGINAL);
    state.0[0].pending = Some([vec![7, 8], vec![9, 10], vec![11, 12]]);
    state.0[0].update();
    assert!(rx.try_recv().is_err());
    state.resume(&output);
    assert_eq!(rx.try_recv().unwrap()[0], [7, 8]);
    state.remove(&output);
    assert_eq!(rx.try_recv().unwrap()[0], ORIGINAL);
}

#[test]
fn exclusive_gamma_lease_roundtrip_and_disconnect_restore() {
    let (client, server) = UnixStream::pair().unwrap();
    let (tx, rx) = mpsc::channel();
    let (stop, stopped) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<Desktop>::new().unwrap();
        let mut desktop = Desktop::new(display.handle()).unwrap();
        Gamma::advertise(&display.handle());
        let mock = screen(tx);
        mock.output.create_global::<Desktop>(&display.handle());
        desktop.gamma.0.push(mock);
        let state = ClientState::for_connection(&server);
        display
            .handle()
            .insert_client(server, Arc::new(state))
            .unwrap();
        loop {
            display.dispatch_clients(&mut desktop).unwrap();
            display.flush_clients().unwrap();
            if !matches!(
                stopped.recv_timeout(Duration::from_millis(1)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                break;
            }
        }
    });
    let wait = || rx.recv_timeout(Duration::from_secs(4)).unwrap();
    {
        let connection = Connection::from_socket(client).unwrap();
        let (globals, mut queue) = registry_queue_init::<Probe>(&connection).unwrap();
        let qh = queue.handle();
        let output: wl_output::WlOutput = globals.bind(&qh, 1..=1, ()).unwrap();
        let manager: Manager = globals.bind(&qh, 1..=1, ()).unwrap();
        let a = manager.get_gamma_control(&output, &qh, 1);
        let b = manager.get_gamma_control(&output, &qh, 2);
        let mut probe = Probe::default();
        queue.roundtrip(&mut probe).unwrap();
        assert_eq!(probe.0, [(1, Some(2)), (2, None)]);
        b.destroy();
        let mut file = tempfile::tempfile().unwrap();
        for sample in 1u16..=6 {
            file.write_all(&sample.to_ne_bytes()).unwrap();
        }
        a.set_gamma(file.as_fd());
        queue.roundtrip(&mut probe).unwrap();
        assert_eq!(wait(), [vec![1, 2], vec![3, 4], vec![5, 6]]);
        a.destroy();
        let c = manager.get_gamma_control(&output, &qh, 3);
        queue.roundtrip(&mut probe).unwrap();
        assert_eq!(wait()[1], ORIGINAL);
        assert_eq!(probe.0.last(), Some(&(3, Some(2))));
        c.set_gamma(file.as_fd());
        queue.roundtrip(&mut probe).unwrap();
        assert_eq!(wait()[2], [5, 6]);
    }
    assert_eq!(wait()[2], ORIGINAL);
    stop.send(()).unwrap();
    worker.join().unwrap();
}
