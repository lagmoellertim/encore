//! What cpal's PipeWire device list leaves out: which nodes are real inputs (it also lists outputs and every app's
//! streams as inputs) and which devices are the defaults.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use pipewire as pw;
use pw::metadata::{Metadata, MetadataListener};
use pw::types::ObjectType;

/// A server that accepts the connection but never answers is given up on after this.
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Default, Clone)]
pub struct Graph {
    /// `node.name` of every audio source.
    pub sources: HashSet<String>,
    pub default_sink: Option<String>,
    pub default_source: Option<String>,
}

/// Reads the graph once, or `None` without a server that answers.
pub fn read() -> Option<Graph> {
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None).ok()?;
    let context = pw::context::ContextRc::new(&mainloop, None).ok()?;
    let core = context.connect_rc(None).ok()?;
    let registry = core.get_registry_rc().ok()?;

    let graph = Rc::new(RefCell::new(Graph::default()));
    // Bound objects and their listeners, alive until the loop is done.
    let bound: Rc<RefCell<Vec<(Metadata, MetadataListener)>>> = Rc::default();

    // The first sync is answered once all objects are announced, the second once the metadata bound meanwhile has
    // sent its properties.
    let pending = Rc::new(RefCell::new((core.sync(0).ok()?, 1u8)));
    let answered = Rc::new(RefCell::new(false));
    let _core_listener = core
        .add_listener_local()
        .done({
            let (core, mainloop) = (core.clone(), mainloop.clone());
            let answered = Rc::clone(&answered);
            move |id, seq| {
                let mut pending = pending.borrow_mut();
                if id != pw::core::PW_ID_CORE || seq != pending.0 {
                    return;
                }
                if pending.1 == 1 {
                    if let Ok(next) = core.sync(0) {
                        *pending = (next, 2);
                        return;
                    }
                }
                *answered.borrow_mut() = true;
                mainloop.quit();
            }
        })
        .register();

    let _registry_listener = registry
        .add_listener_local()
        .global({
            let (registry, graph, bound) = (registry.clone(), Rc::clone(&graph), Rc::clone(&bound));
            move |global| {
                let Some(props) = global.props else { return };
                match global.type_ {
                    ObjectType::Node => {
                        let is_source = props
                            .get(*pw::keys::MEDIA_CLASS)
                            .is_some_and(is_source_class);
                        if let (true, Some(name)) = (is_source, props.get(*pw::keys::NODE_NAME)) {
                            graph.borrow_mut().sources.insert(name.to_owned());
                        }
                    }
                    ObjectType::Metadata if props.get("metadata.name") == Some("default") => {
                        let Ok(metadata) = registry.bind::<Metadata, _>(global) else {
                            return;
                        };
                        let graph = Rc::clone(&graph);
                        let listener = metadata
                            .add_listener_local()
                            .property(move |_, key, _, value| {
                                let name = value.and_then(default_name);
                                match key {
                                    Some("default.audio.sink") => {
                                        graph.borrow_mut().default_sink = name
                                    }
                                    Some("default.audio.source") => {
                                        graph.borrow_mut().default_source = name
                                    }
                                    _ => {}
                                }
                                0
                            })
                            .register();
                        bound.borrow_mut().push((metadata, listener));
                    }
                    _ => {}
                }
            }
        })
        .register();

    let timer = mainloop.loop_().add_timer({
        let mainloop = mainloop.clone();
        move |_| mainloop.quit()
    });
    let _ = timer.update_timer(Some(TIMEOUT), None);

    mainloop.run();
    bound.borrow_mut().clear();

    let done = *answered.borrow();
    done.then(|| graph.take())
}

/// `Audio/Source`, and its variants such as `Audio/Source/Virtual` (noise suppression). `Audio/Source/Internal` is a
/// part of another device that PipeWire hides from device lists.
fn is_source_class(class: &str) -> bool {
    class == "Audio/Source"
        || (class.starts_with("Audio/Source/") && class != "Audio/Source/Internal")
}

/// The node name in a default's metadata value, `{"name":"alsa_output.…"}`.
fn default_name(value: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(value).ok()?;
    Some(json.get("name")?.as_str()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sources_are_inputs() {
        assert!(is_source_class("Audio/Source"));
        assert!(is_source_class("Audio/Source/Virtual"));
        for class in [
            "Audio/Sink",
            "Audio/Source/Internal",
            "Stream/Input/Audio",
            "Stream/Output/Audio",
            "Video/Source",
        ] {
            assert!(!is_source_class(class), "{class}");
        }
    }

    #[test]
    fn default_name_is_read_from_the_metadata() {
        assert_eq!(
            default_name(r#"{"name":"alsa_input.usb-mic"}"#).as_deref(),
            Some("alsa_input.usb-mic")
        );
        assert_eq!(default_name("{}"), None);
        assert_eq!(default_name("broken"), None);
    }
}
