pub mod codec;
pub mod host;
pub mod install;
pub mod manifest;
pub mod options;
pub mod process;
pub mod protocol;
pub mod registry;

pub use protocol::*;

pub use codec::{
    decode_line, encode_message, encode_notification, encode_request, encode_response,
    HandledMessage, Id, IncomingMessage, JsonRpcNotification, JsonRpcRequest, JsonRpcResponse,
    RequestMatcher, RpcError,
};
pub use install::{
    compute_file_sha256, compute_sha256, inspect_zip, install_zip, remove_plugin, InstallError,
    ZipInfo,
};
pub use manifest::{
    ChoiceSpec, CommandResolutionError, Manifest, ManifestError, OptionSpec, OptionType,
    PluginMeta, RunEntry, SUPPORTED_API_VERSION,
};
pub use options::{
    default_value_for_spec, load_options_for_frontend, load_options_for_plugin,
    prepare_options_for_save, save_plugin_options, OptionsError,
};
pub use process::{
    extract_passwords, redact_passwords, Notification, PluginError, PluginProcess, ProcessConfig,
    ProcessState, ProcessTimeouts,
};
pub use host::PluginHost;
pub use registry::{PluginInfo, PluginPaths, PluginRegistry, PluginStatus, RegistryError};

/// The echo plugin's manifest TOML, embedded so the registry can load it in debug builds.
#[cfg(debug_assertions)]
pub const ECHO_MANIFEST_TOML: &str = include_str!("../../../plugins/echo/plugin.toml");
