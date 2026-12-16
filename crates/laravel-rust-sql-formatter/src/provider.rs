//! Service provider registering [`crate::SqlFormatterConfig`], [`crate::SqlFormatterService`],
//! and [`crate::SqlFormatCommand`].

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::command::SqlFormatCommand;
use crate::config::SqlFormatterConfig;
use crate::service::SqlFormatterService;

/// Discovers [`SqlFormatterConfig`], registers the [`SqlFormatterService`] singleton, and adds
/// the `sql:format` console command.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_sql_formatter::SqlFormatterServiceProvider;
///
/// let _app = Application::configure()
///     .with_providers(|providers| {
///         providers.add(SqlFormatterServiceProvider::new());
///     })
///     .create();
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct SqlFormatterServiceProvider;

impl SqlFormatterServiceProvider {
    /// Creates the Laravel service provider.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ServiceProvider for SqlFormatterServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.commands().add::<SqlFormatCommand>();
        app.singleton(|app: Container| async move {
            SqlFormatterService::new(app.config().section::<SqlFormatterConfig>().clone())
                .map_err(|error| laravel::abort_with(500, error.to_string()))
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.resolve::<SqlFormatterService>().await?;
        Ok(())
    }
}
