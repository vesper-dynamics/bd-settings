//! The system services of the pages, through bd-system.
//!
//! bd-system needs a Tokio runtime, which the interface does not have. It runs
//! here on one thread of its own; its answers can be awaited on any executor.
use crate::model::{Outcome, Request, Snapshot};
use bd_system::{
    Authorization, Change, Error, Result, System, Watch,
    audio::{Audio, Volume},
    bluetooth::Bluetooth,
    network::{DeviceKind, Join, Network, Remember},
};
use std::{future::Future, io, sync::Arc, time::Duration};
use tokio::{runtime::Runtime, sync::watch, time::sleep};

/// How long to wait before looking for a lost system bus again.
const RETRY: Duration = Duration::from_secs(5);

/// Follows the services until it is dropped.
pub struct Services {
    runtime: Runtime,
    source: Source,
    state: watch::Receiver<Snapshot>,
}
#[derive(Clone)]
struct Source {
    audio: Audio,
    /// Another system bus, for tests.
    bus: Option<Arc<str>>,
}
impl Source {
    async fn system(&self) -> Result<System> {
        match &self.bus {
            Some(address) => System::connect_to(address).await,
            None => System::connect().await,
        }
    }
}

impl Services {
    /// # Errors
    /// If the system allows no further thread.
    pub fn start() -> io::Result<Self> {
        Self::with(Source {
            audio: Audio::new(),
            bus: None,
        })
    }
    fn with(source: Source) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("bd-system")
            .enable_all()
            .build()?;
        let (send, state) = watch::channel(Snapshot::default());
        runtime.spawn(follow(source.clone(), send));
        Ok(Self {
            runtime,
            source,
            state,
        })
    }
    /// The state now, and each later one with `changed`.
    pub fn state(&self) -> watch::Receiver<Snapshot> {
        self.state.clone()
    }
    /// Do one thing and wait until the service shows it.
    pub fn request(
        &self,
        request: Request,
        authorization: Authorization,
    ) -> impl Future<Output = Result<Outcome>> + Send + use<> {
        let source = self.source.clone();
        let task = self
            .runtime
            .spawn(async move { perform(&source, request, authorization).await });
        async move {
            let ended = |_| Err(Error::Failed("the request ended early".into()));
            task.await.unwrap_or_else(ended)
        }
    }
}

async fn follow(source: Source, send: watch::Sender<Snapshot>) {
    let sound = async {
        let mut watch = source.audio.watch();
        while let Some(change) = watch.next().await {
            send.send_modify(|now| {
                now.outputs = match change {
                    Change::Now(audio) => Snapshot::from(audio).outputs,
                    Change::Unavailable(error) => Some(Err(error.to_string())),
                }
            });
        }
    };
    let others = async {
        loop {
            let Err(error) = follow_bus(&source, &send).await;
            send.send_modify(|now| {
                now.wifi = Some(Err(error.to_string()));
                now.bluetooth = Some(Err(error.to_string()));
            });
            sleep(RETRY).await;
        }
    };
    tokio::join!(sound, others);
}
/// Until the bus is lost.
async fn follow_bus(
    source: &Source,
    send: &watch::Sender<Snapshot>,
) -> Result<std::convert::Infallible> {
    let system = source.system().await?;
    let mut network = Network::new(&system).watch().await?;
    let mut bluetooth = Bluetooth::new(&system).watch().await?;
    loop {
        tokio::select! {
            now = next(&mut network) => {
                let now = now?;
                send.send_modify(|state| state.wifi = Some(now));
            }
            now = next(&mut bluetooth) => {
                let now = now?;
                send.send_modify(|state| state.bluetooth = Some(now));
            }
        }
    }
}
async fn next<T, U: From<T>>(watch: &mut Watch<T>) -> Result<Result<U, String>>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    match watch.next().await {
        Some(Change::Now(now)) => Ok(Ok(now.into())),
        Some(Change::Unavailable(error)) => Ok(Err(error.to_string())),
        None => Err(Error::Failed("the system bus was lost".into())),
    }
}

async fn perform(source: &Source, request: Request, by: Authorization) -> Result<Outcome> {
    let network = async || Ok::<_, Error>(Network::new(&source.system().await?));
    let bluetooth = async || Ok::<_, Error>(Bluetooth::new(&source.system().await?));
    match request {
        Request::Volume(id, value) => {
            let volume = Volume::new(value.into())?;
            source.audio.set_volume(&id, volume).await?;
        }
        Request::Mute(id, muted) => source.audio.set_muted(&id, muted).await?,
        Request::DefaultOutput(device) => source.audio.set_default(&device).await?,
        Request::Wifi(on) => network().await?.set_wifi_enabled(on, by).await?,
        Request::Scan => {
            let network = network().await?;
            let devices = network.snapshot().await?.devices;
            for device in devices.iter().filter(|d| d.kind == DeviceKind::Wifi) {
                network.scan(device, by).await?;
            }
        }
        Request::Join(point, secret) => {
            let network = network().await?;
            let Some((password, remember)) = secret else {
                return join(&network, &point, by).await;
            };
            let join = Join {
                password: Some(password),
                remember,
            };
            network.join(&point, join, by).await?;
        }
        Request::Forget(point) => {
            let network = network().await?;
            for profile in network.profiles().await? {
                if profile.ssid.as_ref() == Some(&point.ssid) {
                    network.forget(&profile, by).await?;
                }
            }
        }
        Request::Bluetooth(adapter, on) => bluetooth().await?.set_powered(&adapter, on).await?,
        Request::Connect(device) => bluetooth().await?.connect(&device).await?,
        Request::Disconnect(device) => bluetooth().await?.disconnect(&device).await?,
    }
    Ok(Outcome::Done)
}
/// Use a saved network, or join an open one.
async fn join(
    network: &Network,
    point: &bd_system::network::AccessPoint,
    by: Authorization,
) -> Result<Outcome> {
    let profiles = network.profiles().await?;
    let saved = profiles
        .iter()
        .find(|p| p.ssid.as_ref() == Some(&point.ssid));
    if let Some(saved) = saved {
        let devices = network.snapshot().await?.devices;
        let device = devices.iter().find(|d| d.interface == point.interface);
        let device = device.ok_or_else(|| Error::Changed("the Wi-Fi adapter is gone".into()))?;
        return match network.connect(saved, device, by).await {
            Ok(_) => Ok(Outcome::Done),
            Err(Error::Refused(_)) => Ok(Outcome::SavedPasswordRefused),
            Err(error) => Err(error),
        };
    }
    if point.security.needs_password() {
        return Ok(Outcome::NeedsPassword);
    }
    let join = Join {
        password: None,
        remember: Remember::OnThisComputer,
    };
    network.join(point, join, by).await?;
    Ok(Outcome::Done)
}

/// What to tell a person about a request that did not work.
pub fn explain(error: &Error) -> String {
    match error {
        Error::Denied(_) => "System policy does not allow this.".into(),
        Error::AuthenticationRequired | Error::Cancelled => "Authentication was cancelled.".into(),
        Error::Changed(_) => "It changed meanwhile. Look again and retry.".into(),
        Error::Unconfirmed(_) => {
            "Asked, but nothing changed yet. Look again before retrying.".into()
        }
        Error::Refused(_) => "The password was not accepted.".into(),
        error => sentence(&error.to_string()),
    }
}
pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bluetooth as Shown, Output, Wifi};
    use bd_system::network::Password;
    use std::{
        io::{BufRead, BufReader, Write},
        path::Path,
        process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    };

    /// bd-testkit's stand-in services on a private bus.
    struct Fixture {
        daemon: Child,
        fakes: Child,
        input: ChildStdin,
        output: BufReader<ChildStdout>,
        folder: tempfile::TempDir,
        services: Services,
    }
    impl Fixture {
        fn new() -> Self {
            let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bd-testkit");
            let folder = tempfile::tempdir().unwrap();
            for tool in ["pw-dump", "wpctl"] {
                let link = folder.path().join(tool);
                std::os::unix::fs::symlink(kit.join("fakes/sound"), link).unwrap();
            }
            let address = format!("unix:path={}/bus", folder.path().display());
            let config = folder.path().join("bus.conf");
            let policy =
                "<allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow own=\"*\"/>";
            let text = format!(
                "<busconfig><listen>{address}</listen><auth>EXTERNAL</auth>\
                 <policy context=\"default\">{policy}</policy></busconfig>"
            );
            std::fs::write(&config, text).unwrap();
            let mut daemon = Command::new("dbus-daemon")
                .args(["--nofork", "--nopidfile", "--print-address"])
                .arg(format!("--config-file={}", config.display()))
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut ready = String::new();
            let printed = daemon.stdout.take().unwrap();
            BufReader::new(printed).read_line(&mut ready).unwrap();
            assert!(!ready.is_empty(), "the private bus did not start");
            let mut fakes = Command::new("python3")
                .arg(kit.join("bd_testkit/system.py"))
                .args([&address, "right password"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let (input, output) = (fakes.stdin.take().unwrap(), fakes.stdout.take().unwrap());
            let mut output = BufReader::new(output);
            output.read_line(&mut ready).unwrap();
            assert!(ready.contains("\"ready\""), "{ready}");
            let source = Source {
                audio: Audio::with_programs(folder.path()),
                bus: Some(address.into()),
            };
            Self {
                daemon,
                fakes,
                input,
                output,
                folder,
                services: Services::with(source).unwrap(),
            }
        }
        fn tell(&mut self, command: serde_json::Value) -> serde_json::Value {
            writeln!(self.input, "{command}").unwrap();
            let mut line = String::new();
            self.output.read_line(&mut line).unwrap();
            let answer: serde_json::Value = serde_json::from_str(&line).unwrap();
            assert!(answer.get("error").is_none(), "{answer}");
            answer["result"].clone()
        }
        fn asked(&mut self) -> Vec<String> {
            serde_json::from_value(self.tell(serde_json::json!(["asked"]))).unwrap()
        }
        fn act(&self, request: Request) -> Result<Outcome> {
            let request = self.services.request(request, Authorization::Silent);
            self.services.runtime.block_on(request)
        }
        fn until(&self, test: impl Fn(&Snapshot) -> bool) -> Snapshot {
            let mut state = self.services.state();
            let wait = async {
                let found = state.wait_for(|now| test(now)).await.unwrap().clone();
                Ok::<_, ()>(found)
            };
            let limit = Duration::from_secs(10);
            let found = async { tokio::time::timeout(limit, wait).await };
            let found = self.services.runtime.block_on(found);
            found.expect("the shown state did not follow").unwrap()
        }
        fn wifi(&self, test: impl Fn(&Wifi) -> bool) -> Wifi {
            let now = self.until(|now| matches!(&now.wifi, Some(Ok(wifi)) if test(wifi)));
            now.wifi.unwrap().unwrap()
        }
        fn bluetooth(&self, test: impl Fn(&Shown) -> bool) -> Shown {
            let now = self.until(|now| matches!(&now.bluetooth, Some(Ok(b)) if test(b)));
            now.bluetooth.unwrap().unwrap()
        }
        fn outputs(&self, test: impl Fn(&[Output]) -> bool) -> Vec<Output> {
            let now = self.until(|now| matches!(&now.outputs, Some(Ok(o)) if test(o)));
            now.outputs.unwrap().unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for child in [&mut self.fakes, &mut self.daemon] {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
    fn point(wifi: &Wifi, name: &str) -> bd_system::network::AccessPoint {
        let found = wifi.points.iter().find(|p| p.name == name).unwrap();
        found.access_point.clone().unwrap()
    }

    #[test]
    fn wifi_is_joined_by_password_and_used_again_when_saved() {
        let mut fixture = Fixture::new();
        let wifi = fixture.wifi(|wifi| wifi.points.len() == 3);
        assert!(wifi.points[0].is_active && wifi.points[0].name == "Home");
        let cafe = point(&wifi, "Cafe");
        let join = |secret: Option<&str>| {
            let secret = secret.map(|text| (Password::new(text), Remember::OnThisComputer));
            Request::Join(cafe.clone(), secret)
        };
        assert_eq!(fixture.act(join(None)), Ok(Outcome::NeedsPassword));
        assert!(fixture.asked().is_empty());

        let wrong = fixture.act(join(Some("wrong password"))).unwrap_err();
        assert_eq!(explain(&wrong), "The password was not accepted.");
        assert!(!format!("{wrong:?}").contains("wrong password"));
        assert_eq!(
            fixture.asked(),
            ["network join Cafe wrong password", "network Delete"]
        );
        assert_eq!(fixture.act(join(Some("right password"))), Ok(Outcome::Done));
        fixture.wifi(|wifi| wifi.points.iter().any(|p| p.name == "Cafe" && p.is_active));

        // Now that it is saved, no password is needed.
        let home = point(&wifi, "Home");
        assert_eq!(fixture.act(Request::Join(home, None)), Ok(Outcome::Done));
        fixture.asked();
        assert_eq!(fixture.act(join(None)), Ok(Outcome::Done));
        assert_eq!(fixture.asked(), ["network ActivateConnection Cafe"]);
        let forget = Request::Forget(cafe.clone());
        assert_eq!(fixture.act(forget), Ok(Outcome::Done));
        assert_eq!(fixture.act(join(None)), Ok(Outcome::NeedsPassword));
    }

    #[test]
    fn switches_follow_the_service_and_failures_are_told() {
        let mut fixture = Fixture::new();
        fixture.wifi(|wifi| wifi.is_enabled);
        fixture.act(Request::Wifi(false)).unwrap();
        fixture.wifi(|wifi| !wifi.is_enabled);
        for (mode, text) in [
            ("deny", "System policy does not allow this."),
            ("ask", "Authentication was cancelled."),
        ] {
            fixture.tell(serde_json::json!(["mode", "network", mode]));
            let error = fixture.act(Request::Wifi(true)).unwrap_err();
            assert_eq!(explain(&error), text);
        }
        fixture.tell(serde_json::json!(["mode", "network", "ignore"]));
        let error = fixture.act(Request::Wifi(true)).unwrap_err();
        assert!(matches!(error, Error::Unconfirmed(_)), "{error:?}");
        fixture.wifi(|wifi| !wifi.is_enabled);
        fixture.tell(serde_json::json!(["stop", "network"]));
        fixture.until(|now| matches!(now.wifi, Some(Err(_))));
        let error = fixture.act(Request::Wifi(true)).unwrap_err();
        assert!(explain(&error).contains("not available"), "{error:?}");
    }

    #[test]
    fn bluetooth_connects_known_devices_and_leaves_replaced_ones_alone() {
        let mut fixture = Fixture::new();
        let now = fixture.bluetooth(|now| now.devices.len() == 1);
        let headset = now.devices[0].device.clone().unwrap();
        fixture.act(Request::Connect(headset.clone())).unwrap();
        fixture.bluetooth(|now| now.devices[0].is_connected);
        fixture.act(Request::Disconnect(headset.clone())).unwrap();
        let adapter = now.adapters[0].adapter.clone().unwrap();
        fixture.act(Request::Bluetooth(adapter, false)).unwrap();
        fixture.bluetooth(|now| !now.adapters[0].is_powered);
        assert_eq!(fixture.asked().len(), 3);
        // The same address on a service that was started again.
        fixture.tell(serde_json::json!(["start", "bluetooth"]));
        let replaced = fixture.act(Request::Connect(headset)).unwrap_err();
        assert!(matches!(replaced, Error::Changed(_)), "{replaced:?}");
        assert!(fixture.asked().is_empty());
    }

    #[test]
    fn sound_changes_exactly_the_shown_output() {
        let fixture = Fixture::new();
        let outputs = fixture.outputs(|outputs| outputs.len() == 2);
        let speakers = outputs.iter().find(|o| o.is_default).unwrap();
        assert_eq!((speakers.volume, speakers.is_muted), (65, false));
        let device = speakers.device.clone().unwrap();
        fixture.act(Request::Volume(device.id, 30)).unwrap();
        fixture.act(Request::Mute(device.id, true)).unwrap();
        fixture.outputs(|o| o.iter().any(|o| o.volume == 30 && o.is_muted));
        let other = outputs.iter().find(|o| !o.is_default).unwrap();
        let headset = other.device.clone().unwrap();
        fixture.act(Request::DefaultOutput(headset)).unwrap();
        fixture.outputs(|o| o.iter().any(|o| o.name == other.name && o.is_default));
        // The same number, but another device.
        std::fs::write(fixture.folder.path().join("sound/serial"), "900").unwrap();
        let replaced = fixture.act(Request::Volume(device.id, 90)).unwrap_err();
        assert!(matches!(replaced, Error::Changed(_)), "{replaced:?}");
        let log = std::fs::read_to_string(fixture.folder.path().join("sound/log")).unwrap();
        assert_eq!(log, "set-volume 42 0.3000\nset-mute 42 1\nset-default 43\n");
    }
}
