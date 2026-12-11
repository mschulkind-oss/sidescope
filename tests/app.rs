mod common {
    #[path = "../common/charts.rs"]
    pub mod charts;
}

#[path = "app/cli.rs"]
mod cli;
#[path = "app/clock_presentation.rs"]
mod clock_presentation;
#[path = "app/compact_config.rs"]
mod compact_config;
#[path = "app/cpu_cores.rs"]
mod cpu_cores;
#[path = "app/layout_sections.rs"]
mod layout_sections;
