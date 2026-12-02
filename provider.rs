use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::client::NetgsmClient;
use crate::integration::config::NetgsmConfig;

/// Registers the `netgsm` config section, the [`NetgsmClient`] singleton and `netgsm:test`.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_netgsm::NetgsmServiceProvider);
/// })
/// ```
///
/// Resolve the client anywhere with `laravel::resolve::<NetgsmClient>().await?` or
/// `Inject<NetgsmClient>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NetgsmServiceProvider;

impl ServiceProvider for NetgsmServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |app| {
            let settings = app.config().section::<NetgsmConfig>();

            Ok(NetgsmClient::new(settings.client_config())?)
        });

        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
