mod common {
    #[path = "../common/charts.rs"]
    pub mod charts;
}

#[path = "charts/chart_compact.rs"]
mod chart_compact;
#[path = "charts/chart_compat.rs"]
mod chart_compat;
#[path = "charts/chart_cookbook.rs"]
mod chart_cookbook;
#[path = "charts/chart_cumulative_facts.rs"]
mod chart_cumulative_facts;
#[path = "charts/chart_cumulative_view.rs"]
mod chart_cumulative_view;
#[path = "charts/chart_facts.rs"]
mod chart_facts;
#[path = "charts/chart_foundation.rs"]
mod chart_foundation;
#[path = "charts/chart_integration.rs"]
mod chart_integration;
#[path = "charts/chart_mapping.rs"]
mod chart_mapping;
#[path = "charts/chart_money.rs"]
mod chart_money;
#[path = "charts/chart_open_interval.rs"]
mod chart_open_interval;
#[path = "charts/chart_profiles.rs"]
mod chart_profiles;
#[path = "charts/chart_quota_wrappers.rs"]
mod chart_quota_wrappers;
#[path = "charts/chart_runtime.rs"]
mod chart_runtime;
#[path = "charts/chart_view.rs"]
mod chart_view;
#[path = "charts/chart_view_repair.rs"]
mod chart_view_repair;
