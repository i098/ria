// Ported from ardia apps/browser/macos/Ardia-macOS/main.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

#[cfg(target_os = "macos")]
mod launch;
#[cfg(target_os = "macos")]
mod providers;
#[cfg(target_os = "macos")]
mod script;

fn main() -> std::process::ExitCode {
    #[cfg(target_os = "macos")]
    {
        use ria_host_mac::launch::host_launch::LaunchEvent;
        launch::start(
            std::rc::Rc::new(|event| match event {
                LaunchEvent::Error(message) => eprintln!("[ria] {message}"),
                LaunchEvent::WindowHostReady(host) => script::run(&host),
                _ => {}
            }),
            std::rc::Rc::new(providers::register),
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        eprintln!("Ria requires macOS");
        std::process::ExitCode::FAILURE
    }
}
