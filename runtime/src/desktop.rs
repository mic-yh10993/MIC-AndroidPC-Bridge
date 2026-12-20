use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Surface lifecycle states tracked by the Wayland window bridge.
///
/// Transitions are strictly ordered:
///   Created -> Configured -> Visible -> Focused
///   Focused -> Blurred -> Focused
///   any -> Closed (terminal)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SurfaceState {
    #[default]
    Created,
    Configured,
    Visible,
    Focused,
    Blurred,
    Closed,
}

impl SurfaceState {
    /// Returns true if this state is terminal.
    pub fn is_terminal(self) -> bool {
        self == SurfaceState::Closed
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SurfaceId(pub u64);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Surface {
    pub id: SurfaceId,
    pub app_id: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pub focused: bool,
    pub state: SurfaceState,
}

impl Surface {
    pub fn new(id: SurfaceId, app_id: String, title: String, width: u32, height: u32) -> Self {
        Self {
            id,
            app_id,
            title,
            width,
            height,
            visible: false,
            focused: false,
            state: SurfaceState::Created,
        }
    }

    /// Applies a DesktopEvent to this surface, returning the new SurfaceState.
    /// Returns an error if the event is invalid for the current state.
    pub fn transition(&mut self, event: &DesktopEvent) -> Result<SurfaceState, String> {
        match event {
            DesktopEvent::CreateSurface {
                id, width, height, ..
            } => {
                if self.id != *id {
                    return Err(format!(
                        "surface id mismatch: expected {}, got {}",
                        self.id, id
                    ));
                }
                if self.state != SurfaceState::Created {
                    return Err("surface already created".into());
                }
                self.state = SurfaceState::Configured;
                self.width = *width;
                self.height = *height;
                Ok(self.state)
            }
            DesktopEvent::ConfigureSurface {
                id, width, height, ..
            } => {
                if self.id != *id {
                    return Err(format!(
                        "surface id mismatch: expected {}, got {}",
                        self.id, id
                    ));
                }
                if self.state == SurfaceState::Closed {
                    return Err("cannot configure a closed surface".into());
                }
                self.state = SurfaceState::Configured;
                self.width = *width;
                self.height = *height;
                Ok(self.state)
            }
            DesktopEvent::CloseSurface { id, .. } => {
                if self.id != *id {
                    return Err(format!(
                        "surface id mismatch: expected {}, got {}",
                        self.id, id
                    ));
                }
                self.state = SurfaceState::Closed;
                self.visible = false;
                self.focused = false;
                Ok(self.state)
            }
            DesktopEvent::ClipboardOffer { .. }
            | DesktopEvent::ClipboardData { .. }
            | DesktopEvent::DropFiles { .. } => {
                if self.state == SurfaceState::Closed {
                    return Err("cannot accept clipboard/drop events on a closed surface".into());
                }
                Ok(self.state)
            }
        }
    }

    /// Marks the surface visible (mapped to the Wayland compositor).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        if visible && self.state == SurfaceState::Configured {
            self.state = SurfaceState::Visible;
        } else if !visible && self.state == SurfaceState::Visible {
            self.state = SurfaceState::Configured;
        }
    }

    /// Marks the surface focused or blurred.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        match (focused, self.state) {
            (true, SurfaceState::Visible) => self.state = SurfaceState::Focused,
            (true, SurfaceState::Blurred) => self.state = SurfaceState::Focused,
            (false, SurfaceState::Focused) => self.state = SurfaceState::Blurred,
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DesktopEvent {
    CreateSurface {
        id: SurfaceId,
        app_id: String,
        title: String,
        width: u32,
        height: u32,
    },
    ConfigureSurface {
        id: SurfaceId,
        width: u32,
        height: u32,
    },
    CloseSurface {
        id: SurfaceId,
    },
    ClipboardOffer {
        mime_types: Vec<String>,
    },
    ClipboardData {
        mime_type: String,
        data: Vec<u8>,
    },
    DropFiles {
        uris: Vec<String>,
    },
}

impl DesktopEvent {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::CreateSurface {
                app_id,
                title,
                width,
                height,
                ..
            } => {
                if app_id.is_empty() || title.is_empty() {
                    return Err("surface app_id and title must not be empty".into());
                }
                validate_dimensions(*width, *height)
            }
            Self::ConfigureSurface { width, height, .. } => validate_dimensions(*width, *height),
            Self::CloseSurface { .. } => Ok(()),
            Self::ClipboardOffer { mime_types } => {
                if mime_types.is_empty() || mime_types.iter().any(|mime| mime.is_empty()) {
                    return Err("clipboard offer must contain MIME types".into());
                }
                Ok(())
            }
            Self::ClipboardData { mime_type, .. } => {
                if mime_type.is_empty() {
                    Err("clipboard MIME type must not be empty".into())
                } else {
                    Ok(())
                }
            }
            Self::DropFiles { uris } => {
                if uris.is_empty() || uris.iter().any(|uri| !uri.starts_with("file://")) {
                    return Err("drop payload must contain file URIs".into());
                }
                Ok(())
            }
        }
    }
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        Err("surface dimensions must be greater than zero".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_resize_and_lifecycle_events_are_valid() {
        let create = DesktopEvent::CreateSurface {
            id: SurfaceId(1),
            app_id: "com.example.editor".into(),
            title: "Editor".into(),
            width: 1024,
            height: 768,
        };
        assert!(create.validate().is_ok());
        assert!(DesktopEvent::ConfigureSurface {
            id: SurfaceId(1),
            width: 1280,
            height: 720,
        }
        .validate()
        .is_ok());
        assert!(DesktopEvent::CloseSurface { id: SurfaceId(1) }
            .validate()
            .is_ok());
    }

    #[test]
    fn clipboard_and_drop_payloads_are_restricted() {
        assert!(DesktopEvent::ClipboardOffer {
            mime_types: vec!["text/plain;charset=utf-8".into()]
        }
        .validate()
        .is_ok());
        assert!(DesktopEvent::DropFiles {
            uris: vec!["file:///home/user/a.txt".into()]
        }
        .validate()
        .is_ok());
        assert!(DesktopEvent::DropFiles {
            uris: vec!["https://example.invalid/a".into()]
        }
        .validate()
        .is_err());
    }

    #[test]
    fn invalid_surface_dimensions_are_rejected() {
        assert!(DesktopEvent::ConfigureSurface {
            id: SurfaceId(1),
            width: 0,
            height: 720,
        }
        .validate()
        .is_err());
    }

    #[test]
    fn surface_lifecycle_transitions_are_ordered() {
        let mut surface = Surface::new(
            SurfaceId(1),
            "com.example.editor".into(),
            "Editor".into(),
            1024,
            768,
        );
        assert_eq!(surface.state, SurfaceState::Created);

        surface
            .transition(&DesktopEvent::ConfigureSurface {
                id: SurfaceId(1),
                width: 1280,
                height: 720,
            })
            .unwrap();
        assert_eq!(surface.state, SurfaceState::Configured);

        surface.set_visible(true);
        assert_eq!(surface.state, SurfaceState::Visible);

        surface.set_focused(true);
        assert_eq!(surface.state, SurfaceState::Focused);

        surface.set_focused(false);
        assert_eq!(surface.state, SurfaceState::Blurred);

        surface.set_focused(true);
        assert_eq!(surface.state, SurfaceState::Focused);

        surface
            .transition(&DesktopEvent::CloseSurface { id: SurfaceId(1) })
            .unwrap();
        assert_eq!(surface.state, SurfaceState::Closed);
        assert!(surface.state.is_terminal());
    }

    #[test]
    fn closed_surface_rejects_further_events() {
        let mut surface = Surface::new(
            SurfaceId(1),
            "com.example.editor".into(),
            "Editor".into(),
            1024,
            768,
        );
        surface
            .transition(&DesktopEvent::CloseSurface { id: SurfaceId(1) })
            .unwrap();

        assert!(surface
            .transition(&DesktopEvent::ConfigureSurface {
                id: SurfaceId(1),
                width: 100,
                height: 100,
            })
            .is_err());
        assert!(surface
            .transition(&DesktopEvent::CloseSurface { id: SurfaceId(1) })
            .is_err());
    }

    #[test]
    fn id_mismatch_is_rejected() {
        let mut surface = Surface::new(
            SurfaceId(1),
            "com.example.editor".into(),
            "Editor".into(),
            1024,
            768,
        );
        assert!(surface
            .transition(&DesktopEvent::ConfigureSurface {
                id: SurfaceId(2),
                width: 100,
                height: 100,
            })
            .is_err());
    }

    #[test]
    fn manager_tracks_multiple_surfaces_and_focus() {
        let mut manager = SurfaceManager::new();
        manager
            .handle_event(DesktopEvent::CreateSurface {
                id: SurfaceId(1),
                app_id: "com.example.editor".into(),
                title: "Editor".into(),
                width: 1024,
                height: 768,
            })
            .unwrap();
        manager
            .handle_event(DesktopEvent::CreateSurface {
                id: SurfaceId(2),
                app_id: "com.example.viewer".into(),
                title: "Viewer".into(),
                width: 800,
                height: 600,
            })
            .unwrap();

        assert_eq!(manager.surface_count(), 2);
        assert!(manager.get(SurfaceId(1)).is_some());
        assert!(manager.get(SurfaceId(2)).is_some());
        assert_eq!(manager.focused_surface_id(), None);

        manager.set_focused(SurfaceId(1), true);
        assert_eq!(manager.focused_surface_id(), Some(SurfaceId(1)));

        manager.set_focused(SurfaceId(1), false);
        manager.set_focused(SurfaceId(2), true);
        assert_eq!(manager.focused_surface_id(), Some(SurfaceId(2)));
    }

    #[test]
    fn manager_close_removes_surface() {
        let mut manager = SurfaceManager::new();
        manager
            .handle_event(DesktopEvent::CreateSurface {
                id: SurfaceId(1),
                app_id: "com.example.editor".into(),
                title: "Editor".into(),
                width: 1024,
                height: 768,
            })
            .unwrap();
        assert_eq!(manager.surface_count(), 1);

        manager
            .handle_event(DesktopEvent::CloseSurface { id: SurfaceId(1) })
            .unwrap();
        assert_eq!(manager.surface_count(), 0);
        assert!(manager.get(SurfaceId(1)).is_none());
        assert_eq!(manager.focused_surface_id(), None);
    }

    #[test]
    fn manager_events_by_app_id() {
        let mut manager = SurfaceManager::new();
        manager
            .handle_event(DesktopEvent::CreateSurface {
                id: SurfaceId(1),
                app_id: "com.example.editor".into(),
                title: "Editor".into(),
                width: 1024,
                height: 768,
            })
            .unwrap();
        manager
            .handle_event(DesktopEvent::CreateSurface {
                id: SurfaceId(2),
                app_id: "com.example.editor".into(),
                title: "Editor Window 2".into(),
                width: 800,
                height: 600,
            })
            .unwrap();

        let editor_surfaces = manager.surfaces_by_app("com.example.editor");
        assert_eq!(editor_surfaces.len(), 2);
    }

    /// Manages multiple Wayland surfaces for Android guest windows.
    ///
    /// Each Android Activity maps to one independent Wayland toplevel surface.
    /// The bridge keeps focus state and provides lookup by app_id for the
    /// desktop shell integration.
    #[derive(Debug, Clone, Default)]
    pub struct SurfaceManager {
        surfaces: BTreeMap<SurfaceId, Surface>,
        focused_id: Option<SurfaceId>,
        next_id: u64,
    }

    impl SurfaceManager {
        pub fn new() -> Self {
            Self {
                surfaces: BTreeMap::new(),
                focused_id: None,
                next_id: 1,
            }
        }

        pub fn surface_count(&self) -> usize {
            self.surfaces.len()
        }

        pub fn get(&self, id: SurfaceId) -> Option<&Surface> {
            self.surfaces.get(&id)
        }

        pub fn get_mut(&mut self, id: SurfaceId) -> Option<&mut Surface> {
            self.surfaces.get_mut(&id)
        }

        pub fn focused_surface_id(&self) -> Option<SurfaceId> {
            self.focused_id
        }

        pub fn surfaces_by_app(&self, app_id: &str) -> Vec<&Surface> {
            self.surfaces
                .values()
                .filter(|s| s.app_id == app_id)
                .collect()
        }

        pub fn handle_event(&mut self, event: DesktopEvent) -> Result<SurfaceState, String> {
            match &event {
                DesktopEvent::CreateSurface { id, .. } => {
                    if self.surfaces.contains_key(id) {
                        return Err(format!("surface {} already exists", id.0));
                    }
                    let surface = Surface::new(
                        *id,
                        event.app_id().unwrap_or_default(),
                        event.title().unwrap_or_default(),
                        event.width().unwrap_or(0),
                        event.height().unwrap_or(0),
                    );
                    self.surfaces.insert(*id, surface);
                    Ok(SurfaceState::Created)
                }
                _ => {
                    let id = event.surface_id().ok_or("event has no surface id")?;
                    let surface = self
                        .surfaces
                        .get_mut(&id)
                        .ok_or_else(|| format!("surface {} not found", id.0))?;
                    let new_state = surface.transition(&event)?;
                    match &event {
                        DesktopEvent::CloseSurface { .. } => {
                            self.surfaces.remove(&id);
                            if self.focused_id == Some(id) {
                                self.focused_id = None;
                            }
                        }
                        DesktopEvent::ConfigureSurface { .. } => {}
                        DesktopEvent::CreateSurface { .. } => unreachable!(),
                        DesktopEvent::ClipboardOffer { .. }
                        | DesktopEvent::ClipboardData { .. }
                        | DesktopEvent::DropFiles { .. } => {}
                    }
                    Ok(new_state)
                }
            }
        }

        pub fn set_focused(&mut self, id: SurfaceId, focused: bool) -> Result<(), String> {
            if !self.surfaces.contains_key(&id) {
                return Err(format!("surface {} not found", id.0));
            }
            if focused {
                self.focused_id = Some(id);
                if let Some(surface) = self.surfaces.get_mut(&id) {
                    surface.set_focused(true);
                }
            } else if self.focused_id == Some(id) {
                if let Some(surface) = self.surfaces.get_mut(&id) {
                    surface.set_focused(false);
                }
                self.focused_id = None;
            }
            Ok(())
        }

        pub fn create_surface(
            &mut self,
            app_id: String,
            title: String,
            width: u32,
            height: u32,
        ) -> SurfaceId {
            let id = SurfaceId(self.next_id);
            self.next_id += 1;
            let surface = Surface::new(id, app_id, title, width, height);
            self.surfaces.insert(id, surface);
            id
        }
    }

    trait DesktopEventExt {
        fn app_id(&self) -> Option<&str>;
        fn title(&self) -> Option<&str>;
        fn width(&self) -> Option<u32>;
        fn height(&self) -> Option<u32>;
        fn surface_id(&self) -> Option<SurfaceId>;
    }

    impl DesktopEventExt for DesktopEvent {
        fn app_id(&self) -> Option<&str> {
            match self {
                DesktopEvent::CreateSurface { app_id, .. } => Some(app_id),
                _ => None,
            }
        }

        fn title(&self) -> Option<&str> {
            match self {
                DesktopEvent::CreateSurface { title, .. } => Some(title),
                _ => None,
            }
        }

        fn width(&self) -> Option<u32> {
            match self {
                DesktopEvent::CreateSurface { width, .. }
                | DesktopEvent::ConfigureSurface { width, .. } => Some(*width),
                _ => None,
            }
        }

        fn height(&self) -> Option<u32> {
            match self {
                DesktopEvent::CreateSurface { height, .. }
                | DesktopEvent::ConfigureSurface { height, .. } => Some(*height),
                _ => None,
            }
        }

        fn surface_id(&self) -> Option<SurfaceId> {
            match self {
                DesktopEvent::CreateSurface { id, .. }
                | DesktopEvent::ConfigureSurface { id, .. }
                | DesktopEvent::CloseSurface { id, .. } => Some(*id),
                _ => None,
            }
        }
    }
}
