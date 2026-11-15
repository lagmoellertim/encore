pub mod codec;
pub mod host;
pub mod install;
pub mod manifest;
pub mod options;
pub mod process;
pub mod registry;

pub use codec::{
    decode_line, encode_message, encode_notification, encode_request, encode_response,
    HandledMessage, Id, IncomingMessage, JsonRpcNotification, JsonRpcRequest, JsonRpcResponse,
    RequestMatcher, RpcError,
};
pub use manifest::{
    ChoiceSpec, CommandResolutionError, Manifest, ManifestError, OptionSpec, OptionType,
    PluginMeta, RunEntry, SUPPORTED_API_VERSION,
};

/// The echo plugin's manifest TOML, embedded so the registry can load it in debug builds.
pub const ECHO_MANIFEST_TOML: &str = include_str!("../../../plugins/echo/plugin.toml");
