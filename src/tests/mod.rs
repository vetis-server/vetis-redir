use crate::{RedirHook, RedirHookConfig};
use cel::{Context, Env};
use compact_str::ToCompactString;
use http::{HeaderValue, StatusCode};
use hyper_body_utils::HttpBody;
use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    sync::Arc,
    task::{Poll, Waker},
};
use vetis::{
    Request, VetisResult, VetisTestResult,
    errors::{ConfigError, VetisError},
    hook::{Hook, HookConfig, HookPhase},
    matcher::{Matcher, MatcherConfig},
};

fn request() -> VetisResult<Request> {
    let inner = http::Request::builder()
        .uri("/original")
        .body(HttpBody::empty())
        .map_err(|e| VetisError::hook(e.to_compact_string()))?;
    Ok(Request::new(inner))
}

fn poll_ready<T>(future: impl Future<Output = VetisResult<T>>) -> VetisResult<T> {
    let mut future = std::pin::pin!(future);
    let waker = Waker::noop();
    let mut context = std::task::Context::from_waker(waker);
    match future
        .as_mut()
        .poll(&mut context)
    {
        Poll::Ready(result) => result,
        Poll::Pending => Err(VetisError::hook("Future unexpectedly remained pending")),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TestMatcherConfig {
    matches: bool,
}

#[typetag::serde(name = "test")]
impl MatcherConfig for TestMatcherConfig {
    fn boxed_clone(&self) -> Box<dyn MatcherConfig> {
        Box::new(self.clone())
    }

    fn boxed_matcher(&self) -> Box<dyn Matcher> {
        Box::new(TestMatcher { matches: self.matches })
    }
}

#[derive(Debug)]
struct TestMatcher {
    matches: bool,
}

impl Matcher for TestMatcher {
    fn compile(&mut self, _engine: Arc<Env>) -> VetisResult<()> {
        Ok(())
    }

    fn is_match(&self, _context: &Context) -> bool {
        self.matches
    }
}

#[test]
fn builder_uses_default_target_and_temporary_status() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder().build()?;

    assert_eq!(config.target(), "http://localhost:8080");
    assert_eq!(config.code(), "temporary");
    Ok(())
}

#[test]
fn builder_applies_custom_target_and_status() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/next")
        .code("permanent")
        .build()?;

    assert_eq!(config.target(), "/next");
    assert_eq!(config.code(), "permanent");
    Ok(())
}

#[test]
fn builder_rejects_empty_target() -> VetisTestResult<()> {
    let result = RedirHookConfig::builder()
        .target("")
        .build();

    assert_eq!(
        result.err(),
        Some(VetisError::config(ConfigError::Hook("Target cannot be empty".to_compact_string(),)))
    );
    Ok(())
}

#[test]
fn config_mutators_update_target_and_status() -> VetisTestResult<()> {
    let mut config = RedirHookConfig::builder().build()?;

    *config.target_mut() = "/updated".to_compact_string();
    *config.code_mut() = "302".to_compact_string();

    assert_eq!(config.target(), "/updated");
    assert_eq!(config.code(), "302");
    Ok(())
}

#[test]
fn hook_exposes_config_and_runs_in_rewrite_phase() -> VetisTestResult<()> {
    let mut hook = RedirHook::new(
        RedirHookConfig::builder()
            .target("/target")
            .build()?,
    );

    assert_eq!(
        hook.config()
            .target(),
        "/target"
    );
    assert_eq!(hook.phase(), HookPhase::Rewrite);

    *hook
        .config_mut()
        .target_mut() = "/changed".to_compact_string();
    assert_eq!(
        hook.config()
            .target(),
        "/changed"
    );
    Ok(())
}

#[test]
fn init_with_no_matcher_keeps_hook_unconditional() -> VetisTestResult<()> {
    let mut hook = RedirHook::new(RedirHookConfig::builder().build()?);

    poll_ready(hook.init())?;
    assert!(
        hook.matcher_mut()
            .is_none()
    );
    assert!(hook.has_matches(&Context::default()));
    Ok(())
}

#[test]
fn init_and_match_with_configured_matcher() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .matcher(TestMatcherConfig { matches: true })
        .build()?;
    let mut hook = RedirHook::new(config);

    poll_ready(hook.init())?;
    assert!(
        hook.matcher_mut()
            .is_some()
    );
    assert!(hook.has_matches(&Context::default()));

    let config = RedirHookConfig::builder()
        .matcher(TestMatcherConfig { matches: false })
        .build()?;
    let mut hook = RedirHook::new(config);
    poll_ready(hook.init())?;
    assert!(!hook.has_matches(&Context::default()));
    Ok(())
}

#[test]
fn config_boxed_clone_and_hook_preserve_values() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/preserved")
        .code("301")
        .build()?;

    let cloned = config.boxed_clone();
    assert!(
        cloned
            .matcher()
            .is_none()
    );
    assert_eq!(format!("{cloned:?}"), format!("{config:?}"));

    let mut hook = config.boxed_hook();
    poll_ready(hook.init())?;
    assert!(hook.has_matches(&Context::default()));
    Ok(())
}

#[test]
fn serde_round_trip_preserves_configuration() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/serialized")
        .code("307")
        .build()?;
    let yaml = serde_yaml_ng::to_string(&config)?;
    let decoded: RedirHookConfig = serde_yaml_ng::from_str(&yaml)?;

    assert_eq!(decoded.target(), "/serialized");
    assert_eq!(decoded.code(), "307");
    Ok(())
}

#[test]
fn temporary_redirect_returns_307_and_location() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/next")
        .code("temporary")
        .build()?;
    let hook = RedirHook::new(config);

    let (_, response) = poll_ready(hook.handle(request()?, None))?;
    let response = response
        .expect("redirect response")
        .into_inner();

    assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(
        response
            .headers()
            .get(http::header::LOCATION),
        Some(&HeaderValue::from_static("/next"))
    );
    Ok(())
}

#[test]
fn permanent_redirect_returns_308_and_location() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/permanent")
        .code("permanent")
        .build()?;
    let hook = RedirHook::new(config);

    let (_, response) = poll_ready(hook.handle(request()?, None))?;
    let response = response
        .expect("redirect response")
        .into_inner();

    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        response
            .headers()
            .get(http::header::LOCATION),
        Some(&HeaderValue::from_static("/permanent"))
    );
    Ok(())
}

#[test]
fn html_redirect_returns_ok_and_location() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/html")
        .code("html")
        .build()?;
    let hook = RedirHook::new(config);

    let (_, response) = poll_ready(hook.handle(request()?, None))?;
    let response = response
        .expect("redirect response")
        .into_inner();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(http::header::LOCATION),
        Some(&HeaderValue::from_static("/html"))
    );
    Ok(())
}

#[test]
fn numeric_redirect_status_is_supported() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/found")
        .code("302")
        .build()?;
    let hook = RedirHook::new(config);

    let (_, response) = poll_ready(hook.handle(request()?, None))?;
    let response = response
        .expect("redirect response")
        .into_inner();

    assert_eq!(response.status(), StatusCode::FOUND);
    Ok(())
}

#[test]
fn invalid_status_code_returns_hook_error() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("/target")
        .code("invalid")
        .build()?;
    let hook = RedirHook::new(config);

    let result = poll_ready(hook.handle(request()?, None));
    assert!(matches!(result, Err(VetisError::Hook(_))));
    Ok(())
}

#[test]
fn invalid_location_header_returns_hook_error() -> VetisTestResult<()> {
    let config = RedirHookConfig::builder()
        .target("bad\nlocation")
        .build()?;
    let hook = RedirHook::new(config);

    let result = poll_ready(hook.handle(request()?, None));
    assert!(matches!(result, Err(VetisError::Hook(_))));
    Ok(())
}
