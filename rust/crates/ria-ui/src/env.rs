// Ria original, no Ardia source.

//! `RIA_OPEN`: the first route at launch.

use crate::route::Route;

/// Read `RIA_OPEN` from the environment of the process. An absent or unknown value opens the home route.
///
/// Call it once at startup, as the host reads the other `RIA_*` variables (`launch_config.rs:150-170`).
pub fn open_route() -> Route {
    route_from(std::env::var("RIA_OPEN").as_deref().unwrap_or(""))
}

/// The route of the value of `RIA_OPEN`, for a host that has already read the environment.
pub fn route_from(open: &str) -> Route {
    Route::parse(open)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_and_unknown_open_the_home_route() {
        assert_eq!(route_from(""), Route::home());
        assert_eq!(route_from("no-such-screen"), Route::home());
    }

    #[test]
    fn a_name_opens_its_route() {
        assert_eq!(route_from("kit-gallery"), Route::KitGallery);
        assert_eq!(route_from("icon-picker"), Route::IconPicker);
        assert_eq!(route_from("settings"), Route::Settings);
        assert_eq!(
            route_from("settings-site=example.com"),
            Route::SettingsSite {
                origin: "example.com".into()
            }
        );
    }
}
