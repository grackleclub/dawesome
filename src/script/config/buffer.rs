//! The buffer size for one run: `--buffer`, `DAWESOME_BUFFER`, then settings.lua.

use crate::script::{Error, ErrorKind};
use crate::spec::{BufferConfig, BufferOrigin};

/// `settings` with the size from `flag`, else `env`, held to `buffer.max`.
/// An empty `env` is unset.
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
    settings.origin = origin;
    Ok(settings)
}
