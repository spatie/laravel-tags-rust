use laravel::config::Env;

/// Register environment-based defaults with package-tools.
///
/// Add this provider through `Application::configure().with_providers(...)`. Application
/// configuration runs afterwards and can override the typed [`Config`] section.
/// Migrations remain explicit; registering this provider never changes the database.
#[must_use]
pub fn service_provider() -> impl laravel::foundation::ServiceProvider {
    spatie_package_tools::Package::<Config>::new("tags").config(|config, env| {
        config.set(Config::from_env(env));
    })
}

/// Optional typed application configuration. Model types are selected through [`crate::HasTags`].
#[derive(Clone, Debug)]
pub struct Config {
    /// Assignment table, defaulting to `taggables`.
    pub table: String,
    /// Prefix of the assignment's owner columns, defaulting to `taggable`.
    pub morph_name: String,
    /// Name-to-slug callback. The locale is provided for language-specific slugging.
    pub slugger: fn(name: &str, locale: &str) -> String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            table: "taggables".into(),
            morph_name: "taggable".into(),
            slugger: |name, _| slug::slugify(name.replace('@', " at ")),
        }
    }
}

impl Config {
    /// Read `TAGS_TABLE` and `TAGS_MORPH_NAME` in an application's `with_config` callback.
    #[must_use]
    pub fn from_env(env: &Env) -> Self {
        Self {
            table: env.get("TAGS_TABLE").unwrap_or_else(|| "taggables".into()),
            morph_name: env
                .get("TAGS_MORPH_NAME")
                .unwrap_or_else(|| "taggable".into()),
            ..Self::default()
        }
    }

    pub(crate) fn current() -> Self {
        laravel::config().get::<Self>().cloned().unwrap_or_default()
    }

    pub(crate) fn owner_id(&self) -> String {
        format!("{}_id", self.morph_name)
    }

    pub(crate) fn owner_type(&self) -> String {
        format!("{}_type", self.morph_name)
    }
}
