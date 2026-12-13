//! Which mark a provider is drawn with (`ProviderInfo::logo`). The drawings themselves are the app's
//! (`logos`, `LogoArt`).

/// A provider's logo (`ProviderInfo::logo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Logo {
    Claude,
    Antigravity,
    Codex,
    Gemini,
    OpenCode,
}
