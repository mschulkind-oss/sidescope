mod common {
    #[path = "../common/charts.rs"]
    pub mod charts;
}

#[path = "charts_cli/charts_cli_capture.rs"]
mod charts_cli_capture;
#[path = "charts_cli/charts_cli_replay.rs"]
mod charts_cli_replay;
#[path = "charts_cli/charts_cli_run.rs"]
mod charts_cli_run;
#[path = "charts_cli/charts_cli_usage.rs"]
mod charts_cli_usage;
