use serde::{Deserialize, Serialize};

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
}
