#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
use ::http::header::LOCATION;
use cel::Context;
use compact_str::ToCompactString;
use http::{HeaderValue, StatusCode};
use serde::{Deserialize, Serialize};
use vetis::{
    Request, Response, Str, VetisFutureResult, VetisHook, VetisResult,
    errors::{ConfigError, VetisError},
    hook::{Hook, HookConfig, HookPhase},
    matcher::{Matcher, MatcherConfig},
};

#[cfg(test)]
mod tests;

/// Builder for creating `RedirHookConfig` instances.
#[derive(Deserialize)]
pub struct RedirHookConfigBuilder<'a> {
    matcher: Option<Box<dyn MatcherConfig>>,
    target: &'a str,
    code: &'a str,
}

impl<'a> RedirHookConfigBuilder<'a> {
    /// Allow set a matcher
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn matcher<M>(mut self, matcher: M) -> Self
    where
        M: MatcherConfig + Send + Sync + 'static,
    {
        self.matcher = Some(Box::new(matcher));
        self
    }

    /// Allow set redirection target.
    ///
    /// # Arguments
    ///
    /// * `target` - Redirect to this uri
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn target(mut self, target: &'a str) -> Self {
        self.target = target;
        self
    }

    /// Allow set redirect code.
    ///
    /// # Arguments
    ///
    /// * `code` - How to redirect
    ///
    /// # Returns
    ///
    /// * `Self` - The builder.
    pub fn code(mut self, code: &'a str) -> Self {
        self.code = code;
        self
    }

    /// Build the `RedirHookConfig` with the configured settings.
    ///
    /// # Returns
    ///
    /// * `VetisResult<RedirHookConfig>` - The `RedirHookConfig` with the configured settings.
    pub fn build(self) -> VetisResult<RedirHookConfig> {
        if self
            .target
            .is_empty()
        {
            return Err(VetisError::config(ConfigError::Hook(
                "Target cannot be empty".to_compact_string(),
            )));
        }

        Ok(RedirHookConfig {
            matcher: self.matcher,
            target: self
                .target
                .to_compact_string(),
            code: self
                .code
                .to_compact_string(),
        })
    }
}

/// Configuration for a proxy path.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct RedirHookConfig {
    matcher: Option<Box<dyn MatcherConfig>>,
    target: Str,
    code: Str,
}

#[typetag::serde(name = "redir")]
impl HookConfig for RedirHookConfig {
    fn matcher(&self) -> Option<&dyn MatcherConfig> {
        self.matcher
            .as_ref()
            .map(|m| m.as_ref())
    }

    fn boxed_clone(&self) -> Box<dyn HookConfig> {
        Box::new(self.clone())
    }

    fn boxed_hook(&self) -> Box<dyn VetisHook> {
        Box::new(RedirHook::new(self.clone()))
    }
}

impl RedirHookConfig {
    /// Creates a new `RedirHookConfigBuilder` with default settings.
    ///
    /// # Returns
    ///
    /// * `RedirHookConfigBuilder` - The builder.
    pub fn builder<'a>() -> RedirHookConfigBuilder<'a> {
        RedirHookConfigBuilder { matcher: None, target: "http://localhost:8080", code: "temporary" }
    }

    /// Returns the target of the proxy path.
    ///
    /// # Returns
    ///
    /// * `&str` - The target of the proxy path.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Returns mutable target of the proxy path.
    ///
    /// # Returns
    ///
    /// * `&mut Str` - The mutable target of the proxy path.
    pub fn target_mut(&mut self) -> &mut Str {
        &mut self.target
    }

    /// Returns the code of the proxy path.
    ///
    /// # Returns
    ///
    /// * `&str` - The code of the proxy path.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Returns mutable code of the proxy path.
    ///
    /// # Returns
    ///
    /// * `&mut Str` - The mutable code of the proxy path.
    pub fn code_mut(&mut self) -> &mut Str {
        &mut self.code
    }
}

/// Proxy path
pub struct RedirHook {
    config: RedirHookConfig,
    matcher: Option<Box<dyn Matcher>>,
}

unsafe impl Send for RedirHook {}
unsafe impl Sync for RedirHook {}

impl RedirHook {
    /// Create a new redir hook with provided configuration
    ///
    /// # Arguments
    ///
    /// * `config` - The redir hook configuration
    ///
    /// # Returns
    ///
    /// * `RedirHook` - The redir hook
    pub fn new(config: RedirHookConfig) -> RedirHook {
        RedirHook { matcher: None, config }
    }

    /// Return reference to the hook configuration
    pub fn config(&self) -> &RedirHookConfig {
        &self.config
    }

    /// Return mutable reference to the hook configuration
    pub fn config_mut(&mut self) -> &mut RedirHookConfig {
        &mut self.config
    }
}

impl Hook for RedirHook {
    fn init<'a>(&'a mut self) -> VetisFutureResult<'a, ()> {
        Box::pin(async move {
            let matcher = self
                .config
                .matcher()
                .map(|matcher_config| matcher_config.boxed_matcher());
            self.matcher = matcher;
            Ok(())
        })
    }

    fn has_matches(&self, context: &Context) -> bool {
        if let Some(matcher) = &self.matcher { matcher.is_match(context) } else { true }
    }

    fn phase(&self) -> HookPhase {
        HookPhase::Rewrite
    }

    fn matcher_mut(&mut self) -> Option<&mut Box<dyn Matcher>> {
        self.matcher
            .as_mut()
    }

    fn handle<'a>(
        &'a self,
        request: Request,
        _response: Option<Response>,
    ) -> VetisFutureResult<'a, (Request, Option<Response>)> {
        let future = async move {
            let status = match self
                .config
                .code
                .as_str()
            {
                "temporary" => StatusCode::TEMPORARY_REDIRECT,
                "permanent" => StatusCode::PERMANENT_REDIRECT,
                "html" => StatusCode::OK,
                code => code
                    .parse::<StatusCode>()
                    .map_err(|e| VetisError::hook(e.to_compact_string()))?,
            };

            let header_value = HeaderValue::from_bytes(
                self.config
                    .target
                    .as_bytes(),
            )
            .map_err(|e| VetisError::hook(e.to_compact_string()))?;
            let response = Response::builder()
                .header(LOCATION, header_value)
                .status(status)
                .empty();
            Ok((request, Some(response)))
        };
        Box::pin(future)
    }
}
