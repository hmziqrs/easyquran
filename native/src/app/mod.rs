use std::{path::PathBuf, rc::Rc};

use eq_core::{
    api::ApiConfig,
    device::DeviceEnv,
    kv::{KeyValue, SecretStore},
    net::Transport,
    quran::{online::QuranApi, store::ArtifactBase},
    sync::round_status::ClientInfo,
};
use nsh_core::prelude::*;

use crate::{
    services::{auth as auth_service, files, storage::NshKv, transport::NshTransport},
    shell,
    stores::{
        auth::{AuthDeps, AuthStore},
        quran::QuranStore,
        sync::{self as sync_stores, SyncStore},
    },
};

pub mod wiring;

pub struct Services {
    pub transport: Rc<dyn Transport>,
    pub kv: Rc<dyn KeyValue>,
    pub secrets: Option<Rc<dyn SecretStore>>,
    pub data_dir: Option<PathBuf>,
    pub api: ApiConfig,
    pub artifact_base: ArtifactBase,
    pub device: DeviceEnv,
}

impl Services {
    pub fn platform() -> Self {
        Self {
            transport: Rc::new(NshTransport),
            kv: Rc::new(NshKv),
            secrets: None,
            data_dir: files::app_data_dir(),
            api: auth_service::api_config(),
            artifact_base: files::dev_quran_dir()
                .map_or_else(ArtifactBase::default, ArtifactBase::Directory),
            device: auth_service::device_env(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Stores {
    pub auth: AuthStore,
    pub quran: QuranStore,
    pub sync: SyncStore,
}

pub fn provide(services: Services) -> Stores {
    let Services {
        transport,
        kv,
        secrets,
        data_dir,
        api,
        artifact_base,
        device,
    } = services;

    let client = ClientInfo {
        platform: device.platform.as_str().to_owned(),
        app_version: device
            .app_version
            .clone()
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned()),
    };
    let quran_api = QuranApi::new(format!("{}/quran", api.base()));

    let auth = AuthStore::with(AuthDeps {
        config: api,
        transport: transport.clone(),
        kv: kv.clone(),
        secrets,
        device,
    });
    provide_context(auth);

    let quran_root = data_dir.as_ref().map_or_else(
        || std::env::temp_dir().join("easyquran").join("quran"),
        |d| d.join("quran"),
    );
    let quran = QuranStore::with_root(transport, quran_api, quran_root, artifact_base);
    provide_context(quran);

    let sync = SyncStore::new(client);
    sync.open_at(data_dir.map(|d| d.join("sync")));
    sync.start();
    sync_stores::provide(sync);
    crate::stores::connectivity::start(sync);

    wiring::connect(auth, sync, kv);
    crate::stores::settings::install();
    crate::features::reminders::start();
    crate::stores::push::listen(auth);
    Stores { auth, quran, sync }
}

pub fn auth_store() -> AuthStore {
    use_context::<AuthStore>().expect("auth store: build under app::provide")
}

pub fn quran_store() -> QuranStore {
    use_context::<QuranStore>().expect("quran store: build under app::provide")
}

pub fn sync_store() -> SyncStore {
    sync_stores::sync_store().expect("sync store: build under app::provide")
}

#[component]
pub fn Root() -> impl IntoElement {
    provide(Services::platform());
    shell::install();
    view().flex_1().child(shell::shell())
}
