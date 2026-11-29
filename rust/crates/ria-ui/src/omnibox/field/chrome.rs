// Ria original, no Ardia source.

//! The form and the chrome of one bar: the values that the pieces of the bar read.

use ria_core::search::site_search::SearchScope;

/// The form of the bar (`variant` of `BarField.tsx:25`): the command panel, the New Tab hero bar, or the sidebar
/// address bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarVariant {
    #[default]
    Panel,
    Hero,
    Sidebar,
}

/// The chrome of one bar: its form, whether it floats, its scope, incognito, and whether the tab has a URL for
/// the Site Controls button.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarChrome {
    pub variant: BarVariant,
    pub floating: bool,
    pub scope: Option<SearchScope>,
    pub incognito: bool,
    pub site_controls: bool,
}
