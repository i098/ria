// Ported from ardia apps/browser/src/components/site/SiteConnection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The connection of a page: the footer chip, the connection row and the certificate details.
//!
//! Changes from Ardia:
//! - A date is written in English as `UI_LOCALE` writes it, from the fixture's calendar date.

use rune::{Color, El, Tx, row};

use super::fixture::{Level, Security, short_date};
use super::parts::chip_button;
use super::tokens::{caution, site_tokens};
use crate::ui::floating::MenuRow;
use crate::ui::floating::popover::panel as metrics;
use crate::ui::primitives::Text;
use crate::ui::theme::{RadiusName, Theme, TypeSize, radius, space};

/// The width of a key of the certificate details (`CERTIFICATE_KEY_WIDTH`).
const CERTIFICATE_KEY_WIDTH: f32 = 82.0;

/// `connectionLook` (SiteConnection.tsx:12-18): the level, chip title, icon and colour of a connection.
pub struct Look {
    pub level: Option<Level>,
    pub chip: &'static str,
    pub icon: &'static str,
    pub color: Option<Color>,
}

const WARNING: &str = "lock.open.trianglebadge.exclamationmark.fill";

pub fn look(security: Option<&Security>, theme: &Theme) -> Look {
    let level = security.map(|s| s.level);
    let (chip, icon, color) = match level {
        Some(Level::Secure) => ("Secure", "lock.fill", None),
        None | Some(Level::Local) => ("Local Page", "info.circle", None),
        Some(Level::Mixed) => ("Not Fully Secure", WARNING, Some(caution())),
        Some(Level::Insecure | Level::CertificateError) => {
            ("Not Secure", WARNING, Some(theme.roles.destructive))
        }
    };
    Look {
        level,
        chip,
        icon,
        color,
    }
}

/// `ConnectionChip` (SiteConnection.tsx:20-23).
pub fn connection_chip<S: 'static>(
    theme: &Theme,
    security: Option<&Security>,
    open: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let look = look(security, theme);
    let tooltip = if open {
        "Hide Connection Details"
    } else {
        "Connection Details"
    };
    chip_button(
        theme,
        "connection",
        look.icon,
        look.chip,
        look.color,
        open,
        Some(tooltip),
        Some(Box::new(on_press)),
    )
}

/// `ConnectionRow` (SiteConnection.tsx:25-42).
pub fn connection_row(theme: &Theme, security: Option<&Security>) -> El {
    let look = look(security, theme);
    let level = look.level;
    let secure = level == Some(Level::Secure);
    let local = matches!(level, None | Some(Level::Local));
    let title = if secure {
        "Connection is secure"
    } else if local {
        "This is a local or internal page"
    } else {
        "Connection is not secure"
    };
    let detail = match level {
        Some(Level::CertificateError) => Some(
            "The site's certificate isn't valid. Don't enter passwords or payment details."
                .to_string(),
        ),
        Some(Level::Mixed) => {
            Some("Parts of this page aren't secure (such as images).".to_string())
        }
        Some(Level::Insecure) => {
            Some("Don't enter sensitive information on this site.".to_string())
        }
        Some(Level::Secure) => security.and_then(|s| s.certificate.as_ref()).map(|c| {
            let by = c
                .issuer
                .organizations
                .first()
                .filter(|o| !o.is_empty())
                .unwrap_or(&c.issuer.common_name);
            format!("Certificate issued by {by}")
        }),
        _ => None,
    };
    let mut row = MenuRow::new(title)
        .icon(look.icon)
        .icon_color(look.color.unwrap_or(theme.roles.icon));
    if let Some(detail) = detail {
        row = row.detail(detail);
    }
    row.build().key("site-connection-row")
}

/// The first 16 bytes of a SHA-256 in pairs, then an ellipsis (SiteConnection.tsx:58).
pub fn short_sha256(sha: &str) -> String {
    let hex: Vec<char> = sha.chars().filter(char::is_ascii_hexdigit).collect();
    let pairs: Vec<String> = hex.chunks(2).map(|c| c.iter().collect()).collect();
    let mut shown: String = pairs.join(" ").chars().take(47).collect();
    shown.push('\u{2026}');
    shown
}

/// The rows of the certificate details (SiteConnection.tsx:49-59).
pub fn certificate_rows(security: &Security) -> Vec<(&'static str, String)> {
    let Some(cert) = security.certificate.as_ref() else {
        return Vec::new();
    };
    let or = |a: &str, b: &str| {
        if a.is_empty() {
            b.to_string()
        } else {
            a.to_string()
        }
    };
    let organizations = cert.subject.organizations.join(", ");
    let mut rows = vec![
        (
            "Issued to",
            or(&cert.subject.common_name, &cert.subject.display_name),
        ),
        ("Organization", or(&organizations, "\u{2014}")),
        (
            "Issued by",
            or(&cert.issuer.common_name, &cert.issuer.display_name),
        ),
        ("Valid from", short_date(cert.valid_from)),
        ("Expires", short_date(cert.valid_until)),
    ];
    if let Some(protocol) = &security.protocol {
        rows.push(("Protocol", protocol.clone()));
    }
    if let Some(sha) = &cert.sha256 {
        rows.push(("SHA-256", short_sha256(sha)));
    }
    rows
}

/// `CertificateDetails` (SiteConnection.tsx:45-75): the certificate in a well, its values selectable.
pub fn certificate_details(theme: &Theme, security: &Security) -> El {
    let site = site_tokens(theme.roles.dark);
    let rows = certificate_rows(security).into_iter().map(|(k, v)| {
        row()
            .w_full()
            .gap(space::M)
            .child(
                Text::new(k)
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_secondary)
                    .build()
                    .w(CERTIFICATE_KEY_WIDTH),
            )
            .child(
                Text::new(v)
                    .size(TypeSize::Caption)
                    .lines(2)
                    .build()
                    .selectable(true)
                    .grow(1.0)
                    .min_w(0.0),
            )
    });
    rune::col()
        .key("site-certificate")
        .mx(metrics::INSET)
        .mt(space::XXS)
        .mb(space::XS)
        .padding(space::M)
        .gap(space::XS)
        .radius(radius(RadiusName::Control))
        .fill(site.certificate_well)
        .children(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::controls::fixture::site_controls_fixture;

    #[test]
    fn sha_is_shortened_to_sixteen_pairs() {
        let s = short_sha256("3a:7f:c2:19:e4:5b:08:d1:6e:92:af:43:b7:0c:58:e1:24:9d");
        assert_eq!(s, "3a 7f c2 19 e4 5b 08 d1 6e 92 af 43 b7 0c 58 e1\u{2026}");
    }

    #[test]
    fn certificate_rows_fall_back() {
        let f = site_controls_fixture();
        let security = f.tab("secure").unwrap().security.clone().unwrap();
        let rows = certificate_rows(&security);
        assert_eq!(rows[0], ("Issued to", "github.com".to_string()));
        assert_eq!(rows[3], ("Valid from", "Mar 4, 2026".to_string()));
        assert!(rows.iter().any(|(k, _)| *k == "Protocol"));
        let expired = f.tab("expired").unwrap().security.clone().unwrap();
        let rows = certificate_rows(&expired);
        assert_eq!(rows[1], ("Organization", "\u{2014}".to_string()));
        assert!(
            !rows
                .iter()
                .any(|(k, _)| *k == "SHA-256" || *k == "Protocol")
        );
    }
}
