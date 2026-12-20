use serde::{Deserialize, Serialize};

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
            DesktopEvent::CreateSurface { id, width, height, .. } => {
                if self.id != *id {
                    return Err(format!("surface id mismatch: expected {}, got {}", self.id, id));
                }
                if self.state != SurfaceState::Created {
                    return Err("surface already created".into());
                }
                self.state = SurfaceState::Configured;
                self.width = *width;
                self.height = *height;
                Ok(self.state)
            }
            DesktopEvent::ConfigureSurface { id, width, height, .. } => {
                if self.id != *id {
                    return Err(format!("surface id mismatch: expected {}, got {}", self.id, id));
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
                    return Err(format!("surface id mismatch: expected {}, got {}", self.id, id));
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
}
