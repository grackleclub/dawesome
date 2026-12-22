//! The buffer size for one run: `--buffer`, then `DAWESOME_BUFFER`,
//! then settings.lua's `buffer.size`.

use crate::script::{Error, ErrorKind};
use crate::spec::BufferConfig;

/// Where a buffer size was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BufferOrigin {
    Flag,
    Env,
    Settings,
}

impl std::fmt::Display for BufferOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Flag => "--buffer",
            Self::Env => crate::env::DAWESOME_BUFFER,
            Self::Settings => "settings.lua: buffer.size",
        })
    }
}

/// `settings` with the size from `flag`, else from `env`, held to the
/// same `buffer.max` as settings.lua's own. An empty `env` is unset.
pub fn buffer(
    mut settings: BufferConfig,
    flag: Option<u32>,
    env: Option<&str>,
) -> Result<BufferConfig, Error> {
    let env = env.filter(|value| !value.is_empty());
    let (frames, origin) = match (flag, env) {
        (Some(frames), _) => (frames, BufferOrigin::Flag),
        (None, Some(value)) => {
            let frames = value.parse().map_err(|_| ErrorKind::BufferEnv {
                value: value.to_string(),
            })?;
            (frames, BufferOrigin::Env)
        }
        (None, None) => return Ok(settings),
    };
    if frames > settings.max {
        return Err(ErrorKind::BufferSize {
            size: frames,
            max: settings.max,
            origin,
        }
        .into());
    }
    // 0 asks for nothing, as in settings.lua
    settings.size = Some(frames).filter(|&frames| frames > 0);
    Ok(settings)
}
