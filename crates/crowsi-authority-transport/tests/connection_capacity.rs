use crate::support::{Topology, now};
use crowsi_authority_transport::{AuthorityBackend, SignedRequest, TransportError};
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

struct Gate {
    state: Mutex<State>,
    opened: Condvar,
    entered: mpsc::Sender<u8>,
}

#[derive(Default)]
struct State {
    active: usize,
    peak: usize,
    released: BTreeSet<u8>,
}

impl Gate {
    fn release(&self, ids: impl IntoIterator<Item = u8>) {
        self.state.lock().expect("gate").released.extend(ids);
        self.opened.notify_all();
    }
}

#[derive(Clone)]
struct Gated(Arc<Gate>);

impl AuthorityBackend for Gated {
    fn handle(&self, request: &SignedRequest) -> Result<Vec<u8>, TransportError> {
        let id = request
            .payload
            .first()
            .copied()
            .ok_or(TransportError::Contract)?;
        let mut state = self
            .0
            .state
            .lock()
            .map_err(|_| TransportError::Unavailable)?;
        state.active += 1;
        state.peak = state.peak.max(state.active);
        self.0
            .entered
            .send(id)
            .map_err(|_| TransportError::Unavailable)?;
        while !state.released.contains(&id) {
            state = self
                .0
                .opened
                .wait(state)
                .map_err(|_| TransportError::Unavailable)?;
        }
        state.active -= 1;
        Ok([request.peer.device_id.as_bytes(), b":", &request.payload].concat())
    }
}

#[test]
fn configured_capacity_bounds_workers_not_lifetime_accepts() {
    let topology = Topology::new();
    let (listener, address) = Topology::listener();
    let (entered, observed) = mpsc::channel();
    let gate = Arc::new(Gate {
        state: Mutex::new(State::default()),
        opened: Condvar::new(),
        entered,
    });
    let server = topology.server(Gated(Arc::clone(&gate)), Duration::from_secs(2));
    let stop = Arc::new(AtomicBool::new(false));
    let task_stop = Arc::clone(&stop);
    let server_task = thread::spawn(move || server.serve_until(&listener, 2, &task_stop));
    let clients = [
        (topology.client_a(&address), b'A', 'a'),
        (topology.client_b(&address), b'B', 'b'),
    ];
    let mut requests = clients.into_iter().map(|(client, payload, nonce)| {
        thread::spawn(move || {
            client.exchange("snapshot", &[payload], &nonce.to_string().repeat(64), now())
        })
    });
    let first_a = requests.next().expect("device A task");
    let first_b = requests.next().expect("device B task");
    let entry_timeout = Duration::from_secs(1);
    let initial = BTreeSet::from([
        observed.recv_timeout(entry_timeout).expect("first entry"),
        observed.recv_timeout(entry_timeout).expect("second entry"),
    ]);
    assert_eq!(initial, BTreeSet::from(*b"AB"));
    let queued = topology.client_a(&address);
    let queued_a = thread::spawn(move || queued.exchange("snapshot", b"C", &"c".repeat(64), now()));
    assert!(matches!(
        observed.recv_timeout(Duration::from_millis(100)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    assert_eq!(gate.state.lock().expect("gate").peak, 2);
    // Free device A first. Device B stays blocked, so the queued device A
    // cannot obtain an unrelated worker slot while its prior permit is held.
    gate.release(*b"A");
    assert_eq!(
        first_a
            .join()
            .expect("device A task")
            .expect("device A response"),
        b"device-a:A"
    );
    assert_eq!(
        observed.recv_timeout(entry_timeout).expect("queued entry"),
        b'C'
    );
    gate.release(*b"BC");
    assert_eq!(
        first_b
            .join()
            .expect("device B task")
            .expect("device B response"),
        b"device-b:B"
    );
    assert_eq!(
        queued_a
            .join()
            .expect("queued A task")
            .expect("queued A response"),
        b"device-a:C"
    );
    assert_eq!(gate.state.lock().expect("gate").peak, 2);
    stop.store(true, Ordering::Release);
    server_task.join().expect("server task").expect("server");
}
